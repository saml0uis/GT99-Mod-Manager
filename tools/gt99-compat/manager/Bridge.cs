using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Web.Script.Serialization;

// View models only. Fingerprinting, validation, imports, publication and recovery
// belong to gt99-compat. Never interpret a .gtmod in the front end.
sealed class FitChoice {
    public string car,body,kit,tyre;
    public int ps,kg;
    public bool pinned;
}
sealed class Race {
    public FitChoice[] choices;
    public string name, key, info;
    public bool tunable;
    public override string ToString(){return name;}
}
sealed class Pack {
    public string review, secondary;
    public Race[] breakdown;
    public string kind, name, title, author, version, description, required, path, id,
                  info, digest, reason, report, output, details, resume;
    public bool staged, stale, yaml, page, archive;
    public override string ToString() { return name ?? Path.GetFileName(path); }
}
sealed class ContentRow {
    public string id, kind, name;
    public override string ToString(){return id+"     "+name;}
}
sealed class Inventory {
    public ContentRow[] rows;
    public string[] issues;
}
sealed class Library {
    public bool recoverPackage, patched, repair, earlier, modified;
    public string digest, version;
    public int jsonCount;
    public string issue;
    internal bool gameOpen;
    internal void PauseForGame() {
        gameOpen = true;
        recoverPackage = false;
        issue = "GT99 is running. Changes are paused until it closes, then the manager will refresh automatically.";
    }
    public string[] titles;
    public Pack[] packs;
}

sealed class ChangePlan {
    public string token,message,job;
    public long peak,retained,backup;
    public bool image;
}
static class Bridge {
    public static Action<string> Progress;
    static Process applying;
    public static void Cancel(){
        try { var p=applying;if(p!=null)p.StandardInput.WriteLine("cancel"); }
        catch(IOException){}catch(InvalidOperationException){}
    }
    public static ChangePlan Plan(string folder,string[] args){
        return new JavaScriptSerializer().Deserialize<ChangePlan>(Run("plan",folder,args));
    }
    internal static readonly string Home = AppDomain.CurrentDomain.BaseDirectory;
    static string Quote(string arg) {
        if (String.IsNullOrEmpty(arg) || arg.Contains("\"") || arg.EndsWith("\\"))
            throw new ArgumentException("Choose the folder containing game.exe.");
        return "\"" + arg + "\"";
    }
    // Another GT99 installation (or an unrelated game.exe) does not own
    // this image. The adapter also checks for a mapped file before writes.
    internal static bool Running(string folder) {
        string target = Path.GetFullPath(Path.Combine(folder, "game.exe"));
        var games = Process.GetProcessesByName("game");
        try {
            foreach (var game in games) {
                try {
                    if (String.Equals(game.MainModule.FileName,target,StringComparison.OrdinalIgnoreCase)) return true;
                } catch (InvalidOperationException) { if(!game.HasExited)return true; }
                catch (System.ComponentModel.Win32Exception) { return true; }
            }
            return false;
        } finally { foreach (var game in games) game.Dispose(); }
    }
    public static string Run(string action, string folder, params string[] args) {
        string exe = Path.Combine(Home, "support", "gt99-compat.exe");
        if (action != "library" && Running(folder))
            throw new InvalidOperationException("Close the game before continuing, then refresh.");
        if(!File.Exists(exe))throw new FileNotFoundException("Missing support tool. Extract the entire ZIP into a new folder and keep support beside the manager.");
        using (var file = File.OpenRead(exe))
        using (var sha = SHA256.Create()) {
            if (BitConverter.ToString(sha.ComputeHash(file)).Replace("-", "") != BuildPin.Adapter)
                throw new InvalidDataException("The compatibility tool has changed. Unpack a fresh manager folder.");
            var start = new ProcessStartInfo(exe, action + " " + Quote(folder) + " " + String.Join(" ", args.Select(Quote))) {
                WorkingDirectory = Path.GetDirectoryName(exe), UseShellExecute = false, CreateNoWindow = true,
                RedirectStandardInput = action=="apply", RedirectStandardOutput = true, RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8
            };
            using (var child = Process.Start(start)) {
                // The game can inherit pipe handles. Wait for the small launch
                // command only, never for the user's game session to close.
                if (action == "play") {
                    child.WaitForExit();
                    if (child.ExitCode == 0) return "";
                }
                if(action=="apply"){
                    var errors=new StringBuilder();
                    child.ErrorDataReceived+=delegate(object sender,DataReceivedEventArgs e){
                        if(e.Data==null)return;
                        if(e.Data.StartsWith("@progress ")){var report=Progress;if(report!=null)report(e.Data.Substring(10));}
                        else errors.AppendLine(e.Data);
                    };
                    applying=child;
                    try {
                        child.BeginErrorReadLine();
                        var result=child.StandardOutput.ReadToEnd();
                        child.WaitForExit();
                        if(child.ExitCode!=0)throw new InvalidDataException(errors.ToString().Trim());
                        return result;
                    }finally{applying=null;}
                }
                var error = child.StandardError.ReadToEndAsync();
                string output = child.StandardOutput.ReadToEnd();
                child.WaitForExit();
                if (child.ExitCode != 0)
                    throw new InvalidDataException(String.IsNullOrWhiteSpace(error.Result)
                        ? "The compatibility check failed. Refresh to check the installation." : error.Result.Trim());
                return output;
            }
        }
    }
    public static Inventory Lookup(string dir) {
        return new JavaScriptSerializer { MaxJsonLength = 8388608 }.Deserialize<Inventory>(Run("inventory",dir));
    }
    public static Library Scan(string dir) {
        var json = Run("library", dir);
        var result = new JavaScriptSerializer { MaxJsonLength = 4194304 }.Deserialize<Library>(json);
        if (Running(dir)) result.PauseForGame();
        return result;
    }
}
