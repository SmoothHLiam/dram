// The iPhone shell: a cart menu, the screen, touch buttons and sound over the Rust core.
import AVFoundation
import SwiftUI

@main
struct DramApp: App {
    var body: some Scene {
        WindowGroup { Menu().preferredColorScheme(.dark) }
    }
}

struct CartFile: Identifiable {
    let url: URL
    let title: String
    var id: URL { url }
}

func bundledCarts() -> [CartFile] {
    let urls = Bundle.main.urls(forResourcesWithExtension: "dram", subdirectory: "carts") ?? []
    return urls.compactMap { url in
        guard let text = try? String(contentsOf: url, encoding: .utf8) else { return nil }
        let line = text.split(separator: "\n").first { $0.hasPrefix("title:") }
        let title = line.map { $0.dropFirst(6).trimmingCharacters(in: .whitespaces) }
        return CartFile(url: url, title: title ?? url.lastPathComponent)
    }.sorted { $0.title < $1.title }
}

struct Menu: View {
    let carts = bundledCarts()
    var body: some View {
        NavigationStack {
            List(carts) { cart in
                NavigationLink(cart.title) { Player(cart: cart) }
            }
            .navigationTitle("Dram")
        }
    }
}

/// Runs the loaded cart at a fixed 60 Hz and publishes the screen.
final class Machine: ObservableObject {
    @Published var image: CGImage?
    @Published var error = ""
    @Published var paused = false
    /// Mask of dram_core button bits: left 1, right 2, up 4, down 8, A 16, B 32.
    private var held: UInt32 = 0
    // Buttons that went down since the last tick, so a tap shorter than a frame still counts.
    private var tapped: UInt32 = 0
    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var owed = 0.0
    private let sound = Sound()

    func start(_ url: URL) {
        guard let text = try? String(contentsOf: url, encoding: .utf8) else {
            error = "Could not read the cart."
            return
        }
        let bytes = Array(text.utf8)
        let ok = dram_load(bytes, bytes.count)
        error = String(cString: dram_error())
        guard ok == 1 else { return }
        sound.start()
        let link = CADisplayLink(target: self, selector: #selector(step))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    /// Set the buttons in `mask` to `bits`, leaving the rest as they are.
    func hold(_ bits: UInt32, mask: UInt32) {
        held = held & ~mask | bits
        tapped |= bits
    }

    func stop() {
        link?.invalidate()
        link = nil
        sound.stop()
    }

    @objc private func step(_ link: CADisplayLink) {
        // Fixed 60 Hz whatever the display rate (120 Hz screens, 30 Hz in Low Power Mode);
        // drop the backlog after a pause or a stall.
        owed = paused || last == 0 ? 0 : min(owed + (link.timestamp - last) * 60, 5)
        last = link.timestamp
        while owed >= 1 {
            owed -= 1
            dram_tick(held | tapped)
            tapped = 0
            sound.push(dram_audio())
        }
        image = Machine.image(from: dram_frame())
        let message = String(cString: dram_error())
        if message != error { error = message }
    }

    private static func image(from rgba: UnsafePointer<UInt8>) -> CGImage? {
        let data = Data(bytes: rgba, count: 160 * 144 * 4) as CFData
        guard let provider = CGDataProvider(data: data) else { return nil }
        return CGImage(
            width: 160, height: 144, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: 160 * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }
}

/// Plays the 735 samples each tick produces. The engine converts 44.1 kHz mono to the device.
final class Sound {
    private let engine = AVAudioEngine()
    private var node: AVAudioSourceNode?
    // shortcut: an array behind a lock on the audio thread, upgrade to a lock-free ring if it crackles
    private var queue = [Float]()
    private let lock = NSLock()

    func start() {
        // .ambient obeys the silent switch and mixes with the player's music
        try? AVAudioSession.sharedInstance().setCategory(.ambient)
        try? AVAudioSession.sharedInstance().setActive(true)
        let format = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 1)!
        let node = AVAudioSourceNode(format: format) { [unowned self] _, _, count, buffers in
            guard let raw = UnsafeMutableAudioBufferListPointer(buffers)[0].mData else { return noErr }
            let out = raw.assumingMemoryBound(to: Float.self)
            lock.lock()
            let have = min(Int(count), queue.count)
            for i in 0..<Int(count) { out[i] = i < have ? queue[i] : 0 }
            queue.removeFirst(have)
            lock.unlock()
            return noErr
        }
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        try? engine.start()
        self.node = node
    }

    func push(_ samples: UnsafePointer<Float>) {
        lock.lock()
        queue.append(contentsOf: UnsafeBufferPointer(start: samples, count: 735))
        // keep latency under 0.1 s
        if queue.count > 4410 { queue.removeFirst(queue.count - 4410) }
        lock.unlock()
    }

    func stop() {
        engine.stop()
        if let node { engine.detach(node) }
        node = nil
        queue = []
    }
}

struct Player: View {
    let cart: CartFile
    @StateObject private var machine = Machine()

    var body: some View {
        VStack(spacing: 12) {
            Group {
                if let image = machine.image {
                    Image(decorative: image, scale: 1).interpolation(.none).resizable()
                } else {
                    Color.black
                }
            }
            .aspectRatio(160.0 / 144.0, contentMode: .fit)
            .accessibilityLabel("Game screen")

            if !machine.error.isEmpty {
                Text(machine.error).font(.footnote.monospaced()).foregroundStyle(.red)
            }
            Spacer()
            HStack(alignment: .center) {
                DPad(machine: machine)
                Spacer()
                HoldButton(label: "B", bit: 32, machine: machine).offset(y: 28)
                HoldButton(label: "A", bit: 16, machine: machine).offset(y: -12)
            }
            Spacer()
            // Pause belongs to the console, so no cart has to implement it.
            Button(machine.paused ? "Resume" : "Pause") { machine.paused.toggle() }
                .buttonStyle(.bordered)
        }
        .padding()
        .background(Color(red: 0.043, green: 0.043, blue: 0.07))
        .navigationTitle(cart.title)
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { machine.start(cart.url) }
        .onDisappear { machine.stop() }
    }
}

private let key = Color(red: 0.17, green: 0.176, blue: 0.26)
private let keyDown = Color(red: 0.36, green: 0.37, blue: 0.47)

/// One pad for all four directions, so a thumb can slide between them and hold diagonals.
struct DPad: View {
    let machine: Machine
    @State private var held: UInt32 = 0
    private let size: CGFloat = 156

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 10).frame(width: size, height: size / 3)
            RoundedRectangle(cornerRadius: 10).frame(width: size / 3, height: size)
        }
        .foregroundStyle(held == 0 ? key : keyDown)
        .frame(width: size, height: size)
        .contentShape(Rectangle())
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged { touch in
                    let (dx, dy) = (touch.location.x - size / 2, touch.location.y - size / 2)
                    let dead = size / 8
                    held = (dx < -dead ? 1 : 0) | (dx > dead ? 2 : 0) | (dy < -dead ? 4 : 0) | (dy > dead ? 8 : 0)
                    machine.hold(held, mask: 15)
                }
                .onEnded { _ in
                    held = 0
                    machine.hold(0, mask: 15)
                }
        )
        .accessibilityLabel("Direction pad")
    }
}

/// A button that is down for as long as a finger is on it.
struct HoldButton: View {
    let label: String
    let bit: UInt32
    let machine: Machine
    @State private var down = false

    var body: some View {
        Circle()
            .fill(down ? keyDown : key)
            .frame(width: 72, height: 72)
            .overlay(Text(label).font(.title2.bold()).foregroundStyle(.white))
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { _ in
                        down = true
                        machine.hold(bit, mask: bit)
                    }
                    .onEnded { _ in
                        down = false
                        machine.hold(0, mask: bit)
                    }
            )
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isButton)
    }
}
