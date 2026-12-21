import AppKit
let svg = NSImage(contentsOfFile: CommandLine.arguments[1])!
let dst = URL(fileURLWithPath:CommandLine.arguments[2])
for n in [16,32,128,256,512] {
    for scale in [1,2] {
        let w = n*scale
        let image = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:w,pixelsHigh:w,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:image)
        let size=CGFloat(w)
        let outer=NSRect(x:size*0.06,y:size*0.06,width:size*0.88,height:size*0.88)
        NSColor.white.setFill()
        NSBezierPath(roundedRect:outer,xRadius:size*0.2,yRadius:size*0.2).fill()
        svg.draw(in:NSRect(x:size*0.165,y:size*0.132,width:size*0.67,height:size*0.735))
        NSGraphicsContext.restoreGraphicsState()
        let suffix=scale==1 ? "" : "@2x"
        try image.representation(using:.png,properties:[:])!.write(to:dst.appendingPathComponent("icon_\(n)x\(n)\(suffix).png"))
    }
}
func icnsBlock(_ name:String,_ block:Data)->Data{
    var out=Data(name.utf8)
    var length=UInt32(block.count+8).bigEndian
    out.append(Data(bytes:&length,count:4))
    out.append(block)
    return out
}
var body=Data()
for (code,name) in [("icp4","16x16"),("icp5","32x32"),("icp6","32x32@2x"),("ic07","128x128"),("ic08","256x256"),("ic09","512x512"),("ic10","512x512@2x")]{
    body.append(icnsBlock(code,try Data(contentsOf:dst.appendingPathComponent("icon_\(name).png"))))
}
try icnsBlock("icns",body).write(to:URL(fileURLWithPath:CommandLine.arguments[3]))
