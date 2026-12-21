import AppKit
import Foundation

let base = URL(string:"http://localhost:3275")!
enum LaunchError: LocalizedError {
    case unavailable, occupied, startup
    var errorDescription:String? {
        switch self {
        case .unavailable: return "Faltan componentes de Filà."
        case .occupied: return "Hay otro servicio en los puertos 3275 o 4275. Ciérralo antes de abrir Filà."
        case .startup: return "No se pudo iniciar Filà. Consulta inicio.log en la carpeta de datos."
        }
    }
}

final class Engines {
    private var running=[Process]()
    let bundle:URL
    let storage:URL
    init(_ root:URL,_ folder:URL){bundle=root;storage=folder}
    func checkPort(_ port:UInt16)->Bool{
        let fd=socket(AF_INET,SOCK_STREAM,0)
        if fd<0{return false}
        defer{close(fd)}
        var a=sockaddr_in()
        a.sin_len=UInt8(MemoryLayout<sockaddr_in>.size)
        a.sin_family=sa_family_t(AF_INET)
        a.sin_port=port.bigEndian
        a.sin_addr.s_addr=inet_addr("127.0.0.1")
        var yes:Int32=1
        setsockopt(fd,SOL_SOCKET,SO_REUSEADDR,&yes,socklen_t(MemoryLayout<Int32>.size))
        return withUnsafePointer(to:&a){ ptr in
            ptr.withMemoryRebound(to:sockaddr.self,capacity:1){
                Darwin.bind(fd,$0,socklen_t(MemoryLayout<sockaddr_in>.size))==0
            }
        }
    }
    func start(demo:Bool)throws {
        guard checkPort(3275),checkPort(4275) else{throw LaunchError.occupied}
        let fm=FileManager.default
        let folder=storage.appendingPathComponent(demo ? "Demo" : "Piloto",isDirectory:true)
        try fm.createDirectory(at:folder,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
        let log=folder.appendingPathComponent("inicio.log")
        if !fm.fileExists(atPath:log.path) {fm.createFile(atPath:log.path,contents:nil,attributes:[.posixPermissions:0o600])}
        let handle=try FileHandle(forWritingTo:log)
        handle.seekToEndOfFile()
        let web=bundle.appendingPathComponent("web",isDirectory:true)
        for file in ["fila-api","node"]{
            let job=Process()
            job.executableURL=bundle.appendingPathComponent(file)
            job.currentDirectoryURL=file=="node" ? web : folder
            job.standardOutput=handle
            job.standardError=handle
            job.standardInput=FileHandle.nullDevice
            var env=["PATH":"/usr/bin:/bin:/usr/sbin:/sbin","HOME":folder.path,"TMPDIR":NSTemporaryDirectory(),"LANG":"es_ES.UTF-8","NEXT_TELEMETRY_DISABLED":"1"]
            if file=="node"{
                job.arguments=["server.js"]
                env["NODE_ENV"]="production"
                env["PORT"]="3275"
                env["HOSTNAME"]="127.0.0.1"
            }else{
                env[demo ? "FILA_DEMO":"FILA_LOCAL"]="1"
                env["FILA_DATA_DIR"]=folder.path
                env["FILA_OCR"]=bundle.appendingPathComponent("fila-ocr").path
            }
            job.environment=env
            try job.run()
            running.append(job)
        }
    }
    func ready(_ mode:String)->Bool{
        for _ in 0..<90 {
            if running.count != 2 || !running.allSatisfy({$0.isRunning}){return false}
            let gate=DispatchSemaphore(value:0)
            var request=URLRequest(url:base.appendingPathComponent("api/health"))
            request.timeoutInterval=1
            request.cachePolicy = .reloadIgnoringLocalCacheData
            URLSession.shared.dataTask(with:request){data,resp,_ in
                if let http=resp as? HTTPURLResponse,http.statusCode==200,
                let data=data,let json=try? JSONSerialization.jsonObject(with:data) as? [String:String],json["status"]=="ok",json["mode"]==mode{gate.signal()}
            }.resume()
            if gate.wait(timeout:.now()+0.35) == .success{return true}
        }
        return false
    }
    func stop(){
        for job in running.reversed() where job.isRunning {job.terminate()}
        for job in running where job.isRunning {job.waitUntilExit()}
        running.removeAll()
    }
    var alive:Bool {running.count==2 && running.allSatisfy({$0.isRunning})}
}

final class Delegate:NSObject,NSApplicationDelegate{
    let window=NSWindow(contentRect:NSRect(x:0,y:0,width:530,height:365),styleMask:[.titled,.closable,.miniaturizable],backing:.buffered,defer:false)
    let status=NSTextField(wrappingLabelWithString:"")
    let pilot=NSButton(title:"Abrir piloto",target:nil,action:nil)
    let demo=NSButton(title:"Explorar demo",target:nil,action:nil)
    var service:Engines!
    var watching:Timer?
    var busy=false
    func applicationDidFinishLaunching(_ note:Notification){
        let home=FileManager.default.urls(for:.applicationSupportDirectory,in:.userDomainMask)[0].appendingPathComponent("Filà",isDirectory:true)
        service=Engines(Bundle.main.resourceURL!,home)
        window.title="Filà"
        window.isReleasedWhenClosed=false
        let icon=NSImageView(image:NSApp.applicationIconImage)
        icon.setFrameSize(NSSize(width:76,height:76))
        icon.heightAnchor.constraint(equalToConstant:76).isActive=true
        icon.widthAnchor.constraint(equalToConstant:76).isActive=true
        let title=NSTextField(labelWithString:"Filà")
        title.font=NSFont.systemFont(ofSize:30,weight:.bold)
        status.alignment = .center
        status.maximumNumberOfLines=4
        status.widthAnchor.constraint(equalToConstant:460).isActive=true
        status.font=NSFont.systemFont(ofSize:14)
        status.stringValue="El piloto empieza vacío. La demo incluye tres cábilas y 500 socios ficticios. Cada entorno guarda sus datos por separado."
        pilot.target=self;pilot.action=#selector(begin)
        demo.target=self;demo.action=#selector(begin)
        pilot.keyEquivalent="\r"
        let buttons=NSStackView(views:[pilot,demo])
        buttons.spacing=12
        let help=NSButton(title:"Guía de uso",target:self,action:#selector(guide))
        let files=NSButton(title:"Carpeta de datos",target:self,action:#selector(storage))
        let quit=NSButton(title:"Salir",target:NSApp,action:#selector(NSApplication.terminate(_:)))
        quit.keyEquivalent="q";quit.keyEquivalentModifierMask = .command
        let actions=NSStackView(views:[help,files,quit])
        let view=NSStackView(views:[icon,title,status,buttons,actions])
        view.orientation = .vertical
        view.spacing=17
        view.alignment = .centerX
        view.translatesAutoresizingMaskIntoConstraints=false
        window.contentView!.addSubview(view)
        NSLayoutConstraint.activate([view.centerXAnchor.constraint(equalTo:window.contentView!.centerXAnchor),view.centerYAnchor.constraint(equalTo:window.contentView!.centerYAnchor)])
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps:true)
    }
    @objc func storage(){
        try? FileManager.default.createDirectory(at:service.storage,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
        NSWorkspace.shared.open(service.storage)
    }
    @objc func guide(){NSWorkspace.shared.open(Bundle.main.resourceURL!.appendingPathComponent("Guia.txt"))}
    @objc func begin(_ sender:NSButton){
        if busy{return}
        if service.alive{NSWorkspace.shared.open(base);return}
        let isDemo=sender===demo
        do{
            busy=true
            demo.isEnabled=false;pilot.isEnabled=false
            status.stringValue="Preparando la aplicación local…"
            try service.start(demo:isDemo)
            DispatchQueue.global(qos:.userInitiated).async{
                let ok=self.service.ready(isDemo ? "demo":"local")
                DispatchQueue.main.async{
                    if !ok{self.fail(LaunchError.startup);return}
                    self.busy=false
                    self.pilot.title="Volver a abrir en el navegador"
                    self.pilot.isEnabled=true
                    self.demo.isHidden=true
                    self.status.stringValue=(isDemo ? "Demo":"Piloto")+" en marcha. Mantén esta ventana abierta mientras trabajas. Al salir se detendrán los servicios. Usa solo datos de prueba."
                    NSWorkspace.shared.open(base)
                    self.watching=Timer.scheduledTimer(withTimeInterval:4,repeats:true){_ in
                        if !self.service.alive{self.fail(LaunchError.startup)}
                    }
                }
            }
        } catch {fail(error)}
    }
    func fail(_ error:Error){
        watching?.invalidate()
        service.stop()
        busy=false
        pilot.title="Abrir piloto"
        pilot.isEnabled=true
        demo.isEnabled=true;demo.isHidden=false
        status.stringValue=error.localizedDescription
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender:NSApplication)->Bool{true}
    func applicationWillTerminate(_ note:Notification){watching?.invalidate();service.stop()}
}

if CommandLine.arguments.count==4 && CommandLine.arguments[1]=="--check"{
    let mode=CommandLine.arguments[2]
    let processes=Engines(Bundle.main.resourceURL!,URL(fileURLWithPath:CommandLine.arguments[3]))
    do{
        try processes.start(demo:mode=="demo")
        defer{processes.stop()}
        guard processes.ready(mode) else{throw LaunchError.startup}
        print("Filà OK · "+mode)
        if let n=ProcessInfo.processInfo.environment["FILA_CHECK_SECONDS"].flatMap(UInt32.init){sleep(n)}
    }catch{processes.stop();print(error.localizedDescription);exit(1)}
}else{
    let app=NSApplication.shared
    let delegate=Delegate()
    app.setActivationPolicy(.regular)
    app.delegate=delegate
    app.run()
}
