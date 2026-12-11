// 저장 이미지 오른쪽 아래에 얹는 "posy · AI 생성" 글자 그림(crates/render/ai-label.png)을 만든다.
// 서버(Cloud Run)에는 한글 글꼴이 없어서, 글자를 미리 그림으로 그려 넣어 둔다.
// 글꼴은 나눔고딕(OFL). 맥에는 시스템 글꼴 자산으로 들어 있다.
// 쓰는 법: swift scripts/ai-label.swift <NanumGothic.ttc 경로> crates/render/ai-label.png
// 문구나 모양을 바꾸면 이 파일을 고쳐 다시 만든다.
import AppKit
import CoreText

let args = CommandLine.arguments
guard args.count == 3 else {
    print("usage: swift scripts/ai-label.swift <NanumGothic.ttc> <out.png>")
    exit(1)
}

let text = "posy · AI 생성"
let fontSize: CGFloat = 48
let padX: CGFloat = 28
let padY: CGFloat = 14

guard let descriptors = CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath: args[1]) as CFURL) as? [CTFontDescriptor],
      let bold = descriptors.first(where: { (CTFontDescriptorCopyAttribute($0, kCTFontNameAttribute) as? String) == "NanumGothicBold" })
else {
    print("NanumGothicBold를 찾지 못했다")
    exit(1)
}
let font = CTFontCreateWithFontDescriptor(bold, fontSize, nil)
let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
    .font: font,
    .foregroundColor: CGColor(red: 1, green: 1, blue: 1, alpha: 1),
]))
let bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
let width = Int(ceil(bounds.width + padX * 2))
let height = Int(fontSize + padY * 2)

let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// 알약 모양 반투명 검정 바탕
let rect = CGRect(x: 0, y: 0, width: width, height: height)
ctx.addPath(CGPath(roundedRect: rect, cornerWidth: CGFloat(height) / 2, cornerHeight: CGFloat(height) / 2, transform: nil))
ctx.setFillColor(CGColor(red: 0, green: 0, blue: 0, alpha: 0.38))
ctx.fillPath()
// 흰 글자를 가운데에 (CoreGraphics는 아래가 y=0)
ctx.textPosition = CGPoint(x: (CGFloat(width) - bounds.width) / 2 - bounds.minX,
                           y: (CGFloat(height) - bounds.height) / 2 - bounds.minY)
CTLineDraw(line, ctx)

let rep = NSBitmapImageRep(cgImage: ctx.makeImage()!)
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))
print("\(args[2]): \(width)x\(height)")
