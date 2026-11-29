pub const MAX_CART_BYTES: usize = 65_536;
pub const MAX_SPRITES: usize = 256;
pub const MAX_SOUNDS: usize = 64;
pub const SOUND_PARAMS: usize = 23;
pub const TRANSPARENT: u8 = 255;

#[derive(Debug, PartialEq)]
pub struct Cart {
    pub title: String,
    pub author: String,
    pub model: String,
    pub prompt: String,
    pub sprites: Vec<[u8; 64]>,
    pub sounds: Vec<[f32; SOUND_PARAMS]>,
    pub code: String,
    /// 1-based line of the file where the code starts, so Lua errors point at the cart.
    pub code_line: usize,
}

const SECTIONS: [&str; 4] = ["--- prompt", "--- sprites", "--- sounds", "--- code"];

impl Cart {
    pub fn parse(text: &str) -> Result<Cart, String> {
        if text.len() > MAX_CART_BYTES {
            return Err(format!(
                "cart is {} bytes, the limit is {MAX_CART_BYTES}",
                text.len()
            ));
        }
        let lines: Vec<&str> = text.lines().collect();
        if lines.first().map(|l| l.trim_end()) != Some("dram 1") {
            return Err("line 1: expected `dram 1`".into());
        }
        // Line index of each section marker, in the required order.
        let mut at = [0usize; 4];
        let mut from = 1;
        for (i, marker) in SECTIONS.iter().enumerate() {
            at[i] = (from..lines.len())
                .find(|&n| lines[n].trim_end() == *marker)
                .ok_or(format!(
                    "missing `{marker}` (sections must be in order: prompt, sprites, sounds, code)"
                ))?;
            from = at[i] + 1;
        }

        let mut header = [None, None, None];
        for (n, line) in lines[1..at[0]].iter().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or(format!("line {}: expected `key: value`", n + 2))?;
            let slot = ["title", "author", "model"]
                .iter()
                .position(|k| *k == key.trim())
                .ok_or(format!("line {}: unknown header `{}`", n + 2, key.trim()))?;
            header[slot] = Some(value.trim().to_string());
        }
        let [title, author, model] = header;

        let mut sprites = Vec::new();
        let mut row = 0;
        for n in at[1] + 1..at[2] {
            let line = lines[n].trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.chars().count() != 8 {
                return Err(format!("line {}: a sprite row is 8 characters", n + 1));
            }
            if row == 0 {
                if sprites.len() == MAX_SPRITES {
                    return Err(format!("line {}: more than {MAX_SPRITES} sprites", n + 1));
                }
                sprites.push([TRANSPARENT; 64]);
            }
            for (x, c) in line.chars().enumerate() {
                let px = match c {
                    '.' => TRANSPARENT,
                    _ => c.to_digit(16).filter(|_| !c.is_ascii_uppercase()).ok_or(format!(
                        "line {}: `{c}` is not a pixel (use 0-9, a-f or .)",
                        n + 1
                    ))? as u8,
                };
                sprites.last_mut().unwrap()[row * 8 + x] = px;
            }
            row = (row + 1) % 8;
        }
        if row != 0 {
            return Err(format!(
                "sprite {} has {row} rows, it needs 8",
                sprites.len() - 1
            ));
        }

        let mut sounds = Vec::new();
        for n in at[2] + 1..at[3] {
            let line = lines[n].trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let nums: Vec<f32> = line
                .split(',')
                .map(|s| s.trim().parse::<f32>())
                .collect::<Result<_, _>>()
                .map_err(|e| format!("line {}: {e}", n + 1))?;
            let params: [f32; SOUND_PARAMS] = nums.try_into().map_err(|v: Vec<f32>| {
                format!(
                    "line {}: a sound is {SOUND_PARAMS} numbers, found {}",
                    n + 1,
                    v.len()
                )
            })?;
            if sounds.len() == MAX_SOUNDS {
                return Err(format!("line {}: more than {MAX_SOUNDS} sounds", n + 1));
            }
            sounds.push(params);
        }

        Ok(Cart {
            title: title.ok_or("missing header `title`")?,
            author: author.ok_or("missing header `author`")?,
            model: model.ok_or("missing header `model`")?,
            prompt: lines[at[0] + 1..at[1]].join("\n"),
            sprites,
            sounds,
            code: lines[at[3] + 1..].join("\n"),
            code_line: at[3] + 2,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = "dram 1\ntitle: T\nauthor: A\nmodel: M\n--- prompt\nmake a game\n--- sprites\n# 0\n01234567\n89abcdef\n........\n........\n........\n........\n........\n........\n--- sounds\n0,0,0.3,0,0.4,0.3,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0\n--- code\n--- a lua comment\nx = 1\n";

    #[test]
    fn parses() {
        let c = Cart::parse(OK).unwrap();
        assert_eq!((c.title.as_str(), c.prompt.as_str()), ("T", "make a game"));
        assert_eq!(c.sprites.len(), 1);
        assert_eq!(c.sprites[0][..9], [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(c.sprites[0][16], TRANSPARENT);
        assert_eq!(c.sounds[0][18], 1.0);
        assert_eq!(c.code, "--- a lua comment\nx = 1");
        assert_eq!(c.code_line, 20);
    }

    #[test]
    fn rejects_bad_carts() {
        let big = format!("{OK}{}", " ".repeat(MAX_CART_BYTES + 1 - OK.len()));
        assert!(Cart::parse(&big).unwrap_err().contains("limit"));
        assert!(Cart::parse(&big[..MAX_CART_BYTES]).is_ok());
        assert!(Cart::parse("nope").is_err());
        assert!(Cart::parse(&OK.replace("author: A\n", "")).unwrap_err().contains("author"));
        assert!(Cart::parse(&OK.replace("01234567", "0123456")).unwrap_err().contains("line 9"));
        assert!(Cart::parse(&OK.replace("01234567", "0123456g")).is_err());
        assert!(Cart::parse(&OK.replace("89abcdef\n", "")).unwrap_err().contains("rows"));
        assert!(Cart::parse(&OK.replace("1,0,0,0,0\n", "1,0,0,0\n")).unwrap_err().contains("23"));
        assert!(Cart::parse(&OK.replace("--- sounds\n", "")).is_err());
    }
}
