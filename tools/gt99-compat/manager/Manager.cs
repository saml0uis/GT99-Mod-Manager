using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;

sealed partial class Manager : Form {
    static readonly Color Ink = Color.FromArgb(17,32,52), Slate = Color.FromArgb(77,95,116),
        Accent = Color.FromArgb(54,232,187), Teal = Color.FromArgb(0,101,85),
        Mint = Color.FromArgb(218,250,239), Paper = Color.FromArgb(238,242,246),
        Amber = Color.FromArgb(138,76,10), Red = Color.FromArgb(164,38,46);
    static readonly string Remember = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "GT99ModManager", "installation.txt");

    readonly ListBox list = new ListBox();
    readonly Button support, contextual, cancelJob, play, add, toggle, restore, choose, refresh, details, unstage, eventsTab, modsTab, edit, lookup;
    readonly Label path, build, installed, badge, title, byline, subtitle, description, info, help, status, hint;
    readonly Panel preview;
    readonly ToolTip tips = new ToolTip();
    readonly ProgressBar progress;
    readonly Font rowFont = Face(11,true), smallFont = Face(9,false);
    string root, lastError;
    bool busy, eventsView=false;
    Library lib;
    Pack Selected { get { return list.SelectedItem as Pack; } }

    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [STAThread]
    public static void Main() {
        SetProcessDPIAware();
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Manager());
    }

    static Font Face(float pt, bool bold) {
        return new Font(bold ? "Segoe UI Semibold" : "Segoe UI", pt, bold ? FontStyle.Bold : FontStyle.Regular);
    }
    static T Place<T>(Control parent,T c,int x,int y,int w,int h) where T:Control {
        c.SetBounds(x,y,w,h);
        parent.Controls.Add(c);
        return c;
    }
    static Label TextAt(Control p,string value,int x,int y,int w,int h,float size,Color fg,bool bold=false) {
        return Place(p,new Label {Text=value,AutoEllipsis=true,UseMnemonic=false,
            Font=Face(size,bold),ForeColor=fg,TextAlign=ContentAlignment.MiddleLeft},x,y,w,h);
    }
    static Button Action(Control p,string text,int x,int y,int w,int h,Color bg,Color fg,EventHandler handler) {
        var b=Place(p,new Button {Text=text,ForeColor=fg,BackColor=bg,FlatStyle=FlatStyle.Flat,
            Font=Face(10,true),UseVisualStyleBackColor=false,Cursor=Cursors.Hand},x,y,w,h);
        b.FlatAppearance.BorderSize=0;
        b.FlatAppearance.MouseOverBackColor=bg==Ink?Slate:ControlPaint.Dark(bg,0.06f);
        b.Click+=handler;
        return b;
    }
    static void Stripes(object sender,PaintEventArgs e) {
        var p=(Control)sender;
        float s=p.Height/82f;
        e.Graphics.ScaleTransform(s,s);
        e.Graphics.SmoothingMode=SmoothingMode.AntiAlias;
        using (var b=new SolidBrush(Accent)) {
            for(int i=0;i<3;i++){
                int x=26+13*i;
                e.Graphics.FillPolygon(b,new Point[]{new Point(x,55),new Point(x+12,27),new Point(x+21,27),new Point(x+9,55)});
            }
            for(int i=0;i<8;i++){
                int x=480+i*36;
                b.Color=Color.FromArgb(16+i*3,Color.White);
                e.Graphics.FillPolygon(b,new Point[]{new Point(x,82),new Point(x+42,0),new Point(x+65,0),new Point(x+23,82)});
            }
        }
    }
    // Keep the full design canvas reachable even on a small desktop.
    // WinForms scales the initial controls. Owner-drawn items use physical pixels.
    static void FitWindow(Form form) {
        form.AutoScroll=true;
        form.Load+=delegate{
            var area=Screen.FromControl(form).WorkingArea;
            form.Size=new Size(Math.Min(form.Width,area.Width),Math.Min(form.Height,area.Height));
            form.Location=new Point(Math.Max(area.Left,Math.Min(form.Left,area.Right-form.Width)),
                Math.Max(area.Top,Math.Min(form.Top,area.Bottom-form.Height)));
        };
    }
    Manager() {
        SuspendLayout();
        AutoScaleDimensions = new SizeF(96,96);
        AutoScaleMode = AutoScaleMode.Dpi;
        Text="GT99 Mod Manager   /   0.3.0   /   Release candidate 1";
        StartPosition=FormStartPosition.CenterScreen;
        MinimumSize=new Size(480,344);
        ClientSize=new Size(962,614);
        BackColor=Paper;
        Font=Face(10,false);
        AllowDrop=true;
        KeyPreview=true;
        var top=Place(this,new Panel {BackColor=Ink},0,0,962,82);
        top.Paint+=Stripes;
        TextAt(top,"GT99",86,14,104,54,24,Color.White,true);
        TextAt(top,"MOD MANAGER",192,21,250,41,13,Accent,true);
        TextAt(top,"RC 1   /   0.3",562,23,195,36,10,Accent,true);
        play=Action(top,"Play GT99   ▶",784,19,152,44,Accent,Ink,async delegate {await Launch();});
        var game=Place(this,new Panel {BackColor=Color.White},0,82,962,78);
        build=TextAt(game,"Select an installation",26,8,325,30,12,Ink,true);
        installed=TextAt(game,"",338,8,184,30,9.5f,Teal,true);
        path=TextAt(game,"Choose the game.exe you normally start.",26,38,485,29,9.5f,Slate);
        lookup=Action(game,"Find IDs",524,19,100,39,Paper,Ink,FindIds);
        tips.SetToolTip(lookup,"Search the installed catalogues and copy a course or car ID for YAML.");
        choose=Action(game,"Choose game…",794,19,142,39,Paper,Ink,Choose);
        restore=Action(game,"Restore original",636,19,146,39,Paper,Ink,async delegate {await Restore();});

        var left=Place(this,new Panel {BackColor=Color.White},26,181,338,374);
        eventsTab=Action(left,"Events",113,12,106,34,Mint,Teal,delegate {ShowTab(true,null);});
        modsTab=Action(left,"Mods",14,12,94,34,Paper,Ink,delegate {ShowTab(false,null);});
        refresh=Action(left,"Refresh",232,12,88,34,Paper,Ink,async delegate {await Scan(null,null);});
        tips.SetToolTip(refresh,"Read MODS and EVENTS again (F5)");
        Place(left,list,0,58,338,234);
        list.IntegralHeight=false;
        list.Height=234;
        list.ItemHeight=58;
        list.DrawMode=DrawMode.OwnerDrawFixed;
        list.BorderStyle=BorderStyle.None;
        list.AccessibleName="Packages";
        list.DrawItem+=DrawRow;
        list.SelectedIndexChanged+=delegate { ShowPack(); };
        add=Action(left,"Import YAML",173,295,147,40,Paper,Ink,Browse);
        create=Action(left,"+ New page",18,295,145,40,Ink,Color.White,async delegate { await Author(null); });
        tips.SetToolTip(create,"Build a new event page or open YAML in the visual editor (Ctrl+N)");
        hint=TextAt(left,"Or drop a YAML event or page folder here",12,338,314,30,9,Slate);
        hint.TextAlign=ContentAlignment.MiddleCenter;

        preview=Place(this,new Panel {BackColor=Color.White},382,181,554,374);
        badge=TextAt(preview,"",24,20,198,29,9,Teal,true);
        badge.TextAlign=ContentAlignment.MiddleCenter;
        details=Action(preview,"Details",436,17,94,34,Paper,Ink,Details);
        edit=Action(preview,"Source",339,17,86,34,Paper,Ink,Edit);
        adapt=Action(preview,"Adapt",173,17,74,34,Paper,Ink,async delegate{if(Selected!=null)await Adapt(Selected.path,null);});
        tips.SetToolTip(adapt,"Review dependencies and create a separate local version. The original stays intact.");
        design=Action(preview,"Editor",255,17,75,34,Mint,Teal,async delegate{await Author(Selected);});
        tips.SetToolTip(design,"Edit or export this YAML page. Disable first to replace an installed version.");
        unstage=Action(preview,"Disable paused event",232,17,193,34,Paper,Ink,async delegate{
            var p=Selected;
            if(!busy&&p!=null&&p.staged&&!lib.patched)
                await Apply("disable","Checking package…","Removed from the next GT99 launch.",p.path,p.path,p.digest);
        });
        title=TextAt(preview,"",23,56,507,47,21,Ink,true);
        byline=TextAt(preview,"",25,103,503,26,10,Slate);
        Place(preview,new Panel {BackColor=Paper},25,145,504,2);
        subtitle=TextAt(preview,"",24,155,507,31,12,Ink,true);
        description=TextAt(preview,"",25,186,504,44,10,Slate);
        info=TextAt(preview,"",25,230,504,40,10,Slate);
        help=TextAt(preview,"",25,272,502,38,9.5f,Teal,true);
        toggle=Action(preview,"Enable",25,313,504,42,Accent,Ink,async delegate {await Change();});
        contextual=Action(preview,"Settings",355,313,174,42,Paper,Ink,async delegate{await ContextAction();});
        contextual.Visible=false;
        support=Action(game,"Pause all",383,19,130,39,Paper,Ink,async delegate{await EventOptions();});
        support.Visible=false;
        tips.SetToolTip(support,"Pause or resume event playback without changing the selected packs.");
        cancelJob=Action(this,"Cancel",821,565,115,35,Paper,Ink,delegate{
            cancelJob.Enabled=false;Bridge.Cancel();Say("Cancel requested. Finishing the current safe step…");
        });
        cancelJob.Visible=false;
        status=TextAt(this,"",26,561,910,45,10,Slate);
        progress=Place(this,new ProgressBar {Style=ProgressBarStyle.Marquee,Visible=false},0,610,962,4);

        DragEnter+=delegate(object sender,DragEventArgs a){
            if(add.Enabled && a.Data.GetDataPresent(DataFormats.FileDrop))a.Effect=DragDropEffects.Copy;
        };
        DragDrop+=async delegate(object sender,DragEventArgs a){
            var files=a.Data.GetData(DataFormats.FileDrop) as string[];
            if(files!=null && files.Length==1)await Import(files[0]);
            else Say("Drop one package at a time.",true);
        };
        KeyDown+=delegate(object sender,KeyEventArgs e){
            if(e.KeyCode==Keys.F5){refresh.PerformClick();e.Handled=true;}
            if(e.Control && e.KeyCode==Keys.N){create.PerformClick();e.Handled=true;}
            if(e.Control && e.KeyCode==Keys.O){add.PerformClick();e.Handled=true;}
        };
        FormClosing+=delegate(object s,FormClosingEventArgs e){if(busy && e.CloseReason==CloseReason.UserClosing)e.Cancel=true;};
        Shown+=async delegate {
            string local=Bridge.Home.TrimEnd('\\');
            if(File.Exists(Path.Combine(local,"game.exe")))root=local;
            else if(File.Exists(Remember)) {
                try {root=File.ReadAllText(Remember).Trim();} catch(IOException){} catch(UnauthorizedAccessException){}
            }
            await Scan(null,null);
        };
        FitWindow(this);
        Load+=delegate{list.ItemHeight=(int)Math.Round(58*top.Width/962.0);};
        ResumeLayout();
    }
    static bool IsEvent(Pack p){return p.yaml||p.archive||p.kind=="legacy"||p.kind=="event";}
    void ShowTab(bool events,string focus){
        eventsView=events;
        var all=lib==null?new Pack[0]:lib.packs;
        int n=all.Count(IsEvent);
        support.Visible=events;lookup.Visible=events;installed.Visible=!events;path.Width=events?support.Left-path.Left-6:lookup.Left-path.Left-6;
        eventsTab.Text="Events   "+n;
        modsTab.Text="Mods   "+(all.Length-n);
        eventsTab.BackColor=events?Mint:Paper;
        eventsTab.ForeColor=events?Teal:Ink;
        modsTab.BackColor=events?Paper:Mint;
        modsTab.ForeColor=events?Ink:Teal;
        if(lib!=null&&lib.recoverPackage)add.Enabled=!events&&!busy;
        add.Text=events?"Import YAML":"+   Add mod";
        create.Visible=events;
        add.Left=events?create.Right+10: create.Left;
        add.Width=hint.Right-6-add.Left;

        tips.SetToolTip(add,events?"Choose a YAML file or a folder’s page.yaml (Ctrl+O)":"Choose a managed or native .gtmod (Ctrl+O)");
        hint.Text=events?"Or drop a YAML event or page folder here":"Or drop a .gtmod package here";
        var rows=all.Where(p=>IsEvent(p)==events).ToArray();
        list.BeginUpdate();
        list.Items.Clear();
        list.Items.AddRange(rows);
        int i=Array.FindIndex(rows,p=>String.Equals(p.path,focus,StringComparison.OrdinalIgnoreCase));
        if(rows.Length!=0)list.SelectedIndex=Math.Max(0,i);
        list.EndUpdate();
        ShowPack();
    }
    void Edit(object sender,EventArgs args) {
        var p=Selected;
        if(busy||p==null||!p.yaml)return;
        try {
            var exe=p.page?Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe"):
                Path.Combine(Environment.SystemDirectory,"notepad.exe");
            Process.Start(new ProcessStartInfo(exe,(p.page?"/select,":"")+"\""+p.path+"\""){UseShellExecute=false});
            Say("Save your YAML changes, then refresh with F5. Changed gameplay needs a new event ID after the first launch.");
        } catch(Exception error){Say(error.Message,true);ShowPack();}
    }
    string State(Pack p){
        switch(p.kind){
            case "managed":return p.reason!=null?"Needs attention":p.stale?"Refresh available":p.staged?"Enabled":"Off";
            case "stock":return "Native   ·   Install in GT99";
            case "legacy":return "External JSON";
            case "event":return p.stale?"Changes pending":p.staged ? (lib.patched?(p.report!=null&&p.report.StartsWith("SKIP")?"Last launch skipped":"Enabled"):"Paused") : lib.patched?"Off":"Needs patch";
            default:return "Unsupported";
        }
    }
    void DrawRow(object sender,DrawItemEventArgs e) {
        if(e.Index<0 || e.Index>=list.Items.Count)return;
        var item=(Pack)list.Items[e.Index];
        bool selected=(e.State & DrawItemState.Selected)!=0;
        var r=e.Bounds;
        float s=r.Height/58f;
        using(var fill=new SolidBrush(selected?Mint:Color.White)){
            e.Graphics.FillRectangle(fill,r);
            if(selected){fill.Color=Teal;e.Graphics.FillRectangle(fill,0,r.Y,4*s,r.Height);}
        }
        var a=r; a.X+=(int)(18*s);a.Width-=2*a.X; a.Y+=(int)(5*s);a.Height=(int)(25*s);
        var flags=TextFormatFlags.NoPrefix|TextFormatFlags.EndEllipsis|TextFormatFlags.VerticalCenter|TextFormatFlags.SingleLine;
        TextRenderer.DrawText(e.Graphics,item.ToString(),rowFont,a,Ink,flags);
        a.Y+=(int)(22*s);
        TextRenderer.DrawText(e.Graphics,State(item)+(item.yaml?(item.page?"   ·   YAML page":"   ·   YAML"):item.archive?"   ·   Earlier preview":""),smallFont,a,item.kind=="blocked"?Red:item.staged?Teal:Slate,flags);
        if(list.Focused)e.DrawFocusRectangle();
    }
    void Say(string message,bool error=false){
        status.Text=message.StartsWith("unsupported game.exe")?
            "This game version is not supported. Choose original Windows 0.9.3 or restore your previous patch first. See Details.":message;
        status.ForeColor=error?Red:Slate;
        tips.SetToolTip(status,message);
        lastError=error?message:null;
    }
    void Busy(bool active,string note=null) {
        busy=active;
        progress.Visible=active;
        UseWaitCursor=active;
        bool known=lib!=null, ready=known&&!active&&lib.issue==null;
        play.Enabled=create.Enabled=add.Enabled=lookup.Enabled=ready&&!lib.repair;
        if(known&&lib.recoverPackage&&!active)add.Enabled=!eventsView;
        create.BackColor=create.Enabled?Ink:Paper;
        play.BackColor=play.Enabled?Accent:Paper;
        restore.Visible=known&&lib.modified;
        support.Enabled=ready&&!lib.repair;
        support.Text=known&&lib.patched?"Pause all":"Enable all";
        support.BackColor=known&&lib.patched?Mint:Paper;
        restore.Enabled=ready;
        choose.Enabled=!active;
        refresh.Enabled=!active && !String.IsNullOrEmpty(root);
        eventsTab.Enabled=modsTab.Enabled=list.Enabled=!active;
        if(note!=null)Say(note);
        ShowPack();
    }
    void ShowPack() {
        var p=Selected;
        bool valid=lib!=null;
        bool repair=valid&&lib.repair;
        bool ready=valid&&!repair;
        Color color=Teal, fill=Mint;
        string label="GET STARTED";
        contextual.Visible=false;
        toggle.Width=details.Right-toggle.Left;
        toggle.Visible=false;
        toggle.Enabled=false;
        details.Visible=valid||lastError!=null;
        unstage.Visible=ready&&!lib.patched&&p!=null&&p.staged&&p.kind=="event";
        unstage.Enabled=unstage.Visible&&!busy&&lib.issue==null;
        edit.Visible=ready&&p!=null&&p.yaml&&!unstage.Visible;
        edit.Enabled=edit.Visible&&!busy&&lib.issue==null;
        edit.Text=p!=null&&p.page?"Files":"Source";
        adapt.Visible=design.Visible=ready&&p!=null&&p.yaml;
        adapt.Enabled=adapt.Visible&&!busy&&lib.issue==null;
        badge.Width=design.Visible?adapt.Left-badge.Left-7:(unstage.Visible?edit.Left:details.Left)-badge.Left-10;
        design.Enabled=design.Visible&&!busy&&lib.issue==null;
        if(unstage.Visible){unstage.Text="Disable";unstage.Left=edit.Left;unstage.Width=edit.Width;}
        byline.Text=subtitle.Text=description.Text=info.Text=help.Text="";
        if(valid&&lib.recoverPackage){
            title.Text="Import the matching package";
            subtitle.Text="Verification pending";
            description.Text=lib.issue;
            help.Text="Use Add mod with the package for this manager version. Editing is paused until verified.";
            label="PACKAGE REQUIRED";color=Amber;
        }else if(!ready || p==null){
            title.Text=repair?"Event reader needs repair":valid?(eventsView?"Add your first event":"Add your first mod"):String.IsNullOrEmpty(root)?"Connect your game":"Check this installation";
            subtitle.Text=repair?"Restore the original game first.":valid?(eventsView?"Import a YAML event or create a page":"Managed packages, cars and tracks"):"Windows retail release 0.9.3";
            description.Text=repair?"Reader is missing or has changed.":valid?(eventsView?"Choose New page or import a YAML event or page.yaml.":"Use Add mod to import a .gtmod package."):"Select the game.exe in your installed game folder.";
            info.Text=repair?"The original backup is verified. Review any unexpected Reader files before enabling event support again.":valid?(eventsView?"Your editable copy stays in EVENTS.":"Open Library → Mods in GT99 to check, install or remove a car or track."):"The manager checks the game before you make changes. Car and track mods use the built-in installer.";
            help.Text=repair?"Your saves and packages stay in place.":valid?"Adding a file leaves game.exe unchanged.":
                String.IsNullOrEmpty(root)?"You can keep launching the game as usual.":"Open Details for the check result. No files were changed.";
            if(repair||(!valid&&!String.IsNullOrEmpty(root))){label="ACTION NEEDED";color=Red;fill=Paper;}
        } else {
            title.Text=p.ToString();
            byline.Text=p.kind=="blocked"?(p.yaml?"Check the event source or installation":"Check package requirements"):p.yaml?(p.page?"YAML page":"YAML event")+"    /    "+(p.required??Path.GetFileName(p.path)):p.kind=="event"?"v"+p.version+"    /    "+p.author+"    /    "+p.required:
                p.kind=="stock"?"Native v1    /    "+p.required:Path.GetFileName(p.path);
            subtitle.Text=p.kind=="blocked"?"Fix before enabling":p.yaml&&p.title==p.name?"Race details":p.title??"Package unavailable";
            description.Text=p.kind=="blocked"?"Open Details for the complete check.":p.description??"Review the details before continuing.";
            info.Text=p.info??p.reason;
            if(p.kind=="managed"){
                byline.Text="v"+p.version+"    /    "+p.required;
                label=p.reason!=null?"NEEDS ATTENTION":p.staged?"ENABLED":"AVAILABLE";
                help.Text=p.reason??(p.stale?"Update available. Review before refreshing.":p.staged?"Enabled for the next game launch.":"Review changes before enabling.");
                if(p.reason!=null||p.stale){color=Amber;fill=Paper;}
                toggle.Text=p.staged?"Disable":"Enable";
                toggle.BackColor=p.staged?Paper:Accent;
                toggle.Visible=true;toggle.Enabled=!busy&&lib.issue==null&&p.reason==null;
                contextual.Visible=p.secondary!=null;
                if(contextual.Visible){
                    contextual.Text=p.secondary=="refresh"?"Refresh":"Settings";
                    contextual.Enabled=toggle.Enabled;
                    toggle.Width=contextual.Left-toggle.Left-10;
                }
            }else if(p.kind=="event") {
                bool live=lib.patched&&p.staged;
                label=live?"EVENT   /   ENABLED":p.staged?"PAUSED   /   STOCK":lib.patched?"EVENT   /   READY":"NEEDS EVENT PATCH";
                if(!lib.patched){fill=Color.FromArgb(255,241,212);color=Amber;}
                help.Text=live?"Go Race → Custom Events → "+p.name:p.staged?"Event support is paused. Enable event support to resume.":lib.patched?"Enable for the next game launch. Normal career saves apply.":"Event support will be included automatically.";
                if(live && p.report!=null && p.report.StartsWith("SKIP")){help.Text="Skipped on last launch. Open Details for the reason.";help.ForeColor=Red;}
                if(p.stale){
                    label="CHANGES PENDING";color=Amber;fill=Paper;
                    help.Text="Disable the previous version first. Review the changes before enabling again.";
                }
                toggle.Visible=!p.stale||lib.patched;toggle.Enabled=!busy&&lib.issue==null;
                toggle.Text=live?"Disable event":lib.patched?"Enable event":"Enable event";
                toggle.UseMnemonic=false;
                toggle.BackColor=live?Paper:Accent;
            }else if(p.kind=="stock"){
                label="STOCK COMPATIBLE";help.Text="No event patch required. Installation status is checked in GT99.";
            }else if(p.kind=="legacy"){
                if(!lib.patched){toggle.Visible=true;toggle.Enabled=!busy&&lib.issue==null;toggle.Text="Enable event";toggle.BackColor=Accent;}
                label=lib.patched?"EXTERNAL JSON":"JSON   /   PAUSED";help.Text=lib.patched?"See Details for the last launch report.":"Needs patch. Existing files activate on install.";
            }else{
                label="NEEDS ATTENTION";color=Red;fill=Paper;help.Text=p.yaml?"Save any corrections and refresh with F5.":"No changes made. Open Details for the full reason.";
            }
        }
        badge.Text=label;badge.ForeColor=color;badge.BackColor=fill;
        if(valid && lib.gameOpen) {
            help.Text="Close GT99 to resume editing. This view will refresh automatically.";
            help.ForeColor=Amber;
        } else help.ForeColor=help.Text.StartsWith("Skipped")?Red:Teal;
    }
    async Task Scan(string focus,string message) {
        if(String.IsNullOrEmpty(root)){
            Busy(false);Say("Choose your game to check compatibility.");return;
        }
        if(focus==null && Selected!=null)focus=Selected.path;
        Busy(true,"Checking game and packages…");
        path.Text=root;tips.SetToolTip(path,root);
        try{
            var result=await Task.Run(()=>Bridge.Scan(root));
            lib=result;
            if(lib.gameOpen) WatchGameExit(lib,root);
            if(lib.recoverPackage)eventsView=false;
            var target=lib.packs.FirstOrDefault(p=>String.Equals(p.path,focus,StringComparison.OrdinalIgnoreCase));
            ShowTab(target!=null?IsEvent(target):eventsView,focus);
            build.Text="GT99   0.9.3     /     "+(lib.recoverPackage?"Package required":lib.repair?"Repair needed":lib.modified?"Managed":"Original");
            installed.Text=lib.titles.Length==0?"No titles detected":String.Join(" · ",lib.titles)+(lib.titles.Length==1?" detected":"");
            tips.SetToolTip(build,lib.recoverPackage?lib.issue:"Verified game.exe SHA-256\n"+lib.digest+"\nOpen Details for the full installation check.");
            string migration=lib.repair?"Reader missing or changed. Restore original before enabling again.":
                lib.earlier?"Earlier event support verified. To upgrade, restore original and review the event patch again. Keep EVENTS.":null;
            Say(lib.issue??message??migration??(lib.modified?"Enabled changes are available when you start game.exe.":"Verified original. Select a package to review its details."),lib.issue!=null);
            try{
                Directory.CreateDirectory(Path.GetDirectoryName(Remember));
                File.WriteAllText(Remember,root);
            } catch(Exception e){Say("Game verified. Could not remember this folder. "+e.Message,true);}
        }catch(Exception e){
            list.Items.Clear();lib=null;tips.SetToolTip(build,"");build.Text="Installation unavailable";installed.Text="";
            ShowTab(eventsView,null);Say(e.Message,true);
        }finally{Busy(false);}
    }
    async void FindIds(object sender,EventArgs args){
        if(busy)return;
        Busy(true,"Reading installed course and car names…");
        try{
            var data=await Task.Run(()=>Bridge.Lookup(root));
            using(var dlg=new Form{Text="Installed content",ClientSize=new Size(640,478),BackColor=Color.White,
                StartPosition=FormStartPosition.CenterParent,ShowInTaskbar=false,AutoScroll=true,FormBorderStyle=FormBorderStyle.FixedDialog,
                AutoScaleMode=AutoScaleMode.Dpi,AutoScaleDimensions=new SizeF(96,96),MaximizeBox=false,MinimizeBox=false}){
                TextAt(dlg,"Find a content ID",21,10,590,40,16,Ink,true);
                TextAt(dlg,"Search by ID, name or class. Body styles are estimates. Import checks the files.",23,50,600,32,10,Slate);
                var filter=Place(dlg,new TextBox{Font=Face(12,false),AccessibleName="Search name or ID"},24,91,420,30);
                var type=Place(dlg,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,Font=Face(11,false),AccessibleName="Kind"},456,91,159,30);
                type.Items.AddRange(new object[]{"Courses","Cars"});
                type.SelectedIndex=0;
                var results=Place(dlg,new ListBox{Font=Face(10,false),IntegralHeight=false,HorizontalScrollbar=true,AccessibleName="Installed IDs"},24,134,591,269);
                var note=TextAt(dlg,"",24,416,385,42,10,Teal,true);
                var copy=Action(dlg,"Copy ID",432,416,183,40,Accent,Ink,delegate{
                    var row=results.SelectedItem as ContentRow;
                    if(row==null)return;
                    try{Clipboard.SetText(row.id);note.Text="Copied   "+row.id;}
                    catch(ExternalException){note.Text="Clipboard busy. Try again.";}
                });
                EventHandler update=delegate{
                    var kind=type.SelectedIndex==0?"courses":"cars";
                    var rows=data.rows.Where(row=>row.kind==kind&&row.ToString().IndexOf(filter.Text.Trim(),StringComparison.OrdinalIgnoreCase)>=0).ToArray();
                    results.BeginUpdate();
                    results.Items.Clear();
                    results.Items.AddRange(rows);
                    copy.Enabled=rows.Length>0;
                    if(rows.Length>0)results.SelectedIndex=0;
                    results.EndUpdate();
                    note.Text=rows.Length+" matches";
                };
                filter.TextChanged+=update;
                type.SelectedIndexChanged+=update;
                results.DoubleClick+=delegate{copy.PerformClick();};
                dlg.AcceptButton=copy;
                update(null,null);
                if(data.issues.Length>0)MessageBox.Show(this,String.Join("\n",data.issues),"Some catalogues are unavailable",MessageBoxButtons.OK,MessageBoxIcon.Warning);
                dlg.ActiveControl=filter;
                dlg.ShowDialog(this);
                Say("Add the ID to your YAML and press F5 to check your edits.");
            }
        }catch(Exception e){Say(e.Message,true);}
        finally{Busy(false);}
    }
    async void Choose(object sender,EventArgs e) {
        using(var d=new OpenFileDialog{Title="Choose GT99 0.9.3",Filter="GT99 (game.exe)|game.exe",RestoreDirectory=true}) {
            if(d.ShowDialog(this)!=DialogResult.OK)return;
            root=Path.GetDirectoryName(d.FileName);
            await Scan(null,null);
        }
    }
    async void Browse(object sender,EventArgs e) {
        using(var d=new OpenFileDialog{Title=eventsView?"Choose an event or page.yaml":"Choose a mod package",Filter=eventsView?"YAML event or page.yaml|*.yaml;*.yml":"GT99 mod package|*.gtmod",
                RestoreDirectory=true,InitialDirectory=Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments)}){
            if(d.ShowDialog(this)==DialogResult.OK)await Import(d.FileName);
        }
    }
    async Task Import(string file) {
        if(!add.Enabled)return;
        if(Directory.Exists(file))file=Path.Combine(file,"page.yaml");
        var name=Path.GetFileName(file);
        bool mod=String.Equals(Path.GetExtension(file),".gtmod",StringComparison.OrdinalIgnoreCase);
        if(String.Equals(name,"page.yaml",StringComparison.OrdinalIgnoreCase)){
            if(!File.Exists(file)){Say("Choose a folder containing page.yaml and numbered events.",true);return;}
            name=Path.Combine(Path.GetFileName(Path.GetDirectoryName(file)),name);
        }
        if(lib!=null&&lib.recoverPackage&&!mod)return;
        if(!mod){
            Busy(true,"Checking installed dependencies…");
            string failure=null;
            try{await Task.Run(()=>Bridge.Run("import",root,file));}
            catch(Exception ex){failure=ex.Message;}
            if(failure!=null){await Adapt(file,failure);return;}
            await Scan(Path.Combine(root,"EVENTS",name),"Copied to EVENTS. Review the event before enabling.");
            return;
        }
        Busy(true,"Checking package…");
        try{
            string imported=(await Task.Run(()=>Bridge.Run("import",root,file))).Trim();
            bool managed=Path.IsPathRooted(imported)&&File.Exists(imported);
            await Scan(managed?imported:Path.Combine(root,"MODS",name),managed?"Package imported. Review the available actions.":"Added to MODS. Finish installation in GT99 → Library → Mods.");
        }catch(Exception e){Busy(false);Say(e.Message,true);}
    }
    async Task Apply(string action,string note,string message,string focus,params string[] args) {
        if(busy)return;
        Busy(true,note);
        string error=null;
        try {await Task.Run(()=>Bridge.Run(action,root,args));}
        catch(Exception e){error=e.Message;}
        await Scan(focus,error==null?message:null);
        if(error!=null){Say(error,true);Busy(false);}
    }
    static string SizeOf(long n){
        return Math.Abs(n)<1048576 ? "< 1 MiB" : (Math.Abs(n)/1048576.0).ToString("0.0")+" MiB";
    }
    bool Review(ChangePlan p,string titleText){
        using(var d=new Form {Text="Review changes",ClientSize=new Size(600,394),BackColor=Color.White,StartPosition=FormStartPosition.CenterParent,
            ShowInTaskbar=false,FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false,AutoScroll=true}){
            TextAt(d,titleText,24,15,550,42,16,Ink,true);
            TextAt(d,root,25,60,550,26,10,Teal);
            TextAt(d,p.message,25,92,548,94,11,Ink);
            string drive=Path.GetPathRoot(root);
            string budget=p.peak>=1048576?drive+"   Estimated extra space during setup   "+SizeOf(p.peak)+"\n"+
                (p.retained<0?"Space released afterward   ":"Extra space kept afterward   ")+SizeOf(p.retained):"Small settings change on "+drive;
            TextAt(d,budget,25,191,550,55,10,Slate,true);
            TextAt(d,p.image?"Changes game.exe for all profiles. "+(p.backup>0?"Keeps one verified original backup.":"Uses your verified backup.")+" Back up saves before playing.":"The change applies to all profiles on this installation.",25,251,550,64,10,Slate);
            var no=Action(d,"Cancel",24,329,144,42,Paper,Ink,delegate{d.DialogResult=DialogResult.Cancel;});
            var yes=Action(d,"Apply",333,329,242,42,Accent,Ink,delegate{d.DialogResult=DialogResult.OK;});
            yes.Name="Consent";d.CancelButton=no;d.AcceptButton=no;d.ActiveControl=no;
            return d.ShowDialog(this)==DialogResult.OK;
        }
    }
    async Task ReviewChange(string heading,string focus,params string[] args){
        if(busy||lib==null)return;
        Busy(true,"Checking requirements and disk space…");
        string error=null;
        try{
            var plan=await Task.Run(()=>Bridge.Plan(root,args));
            if(!Review(plan,heading))return;
            cancelJob.Visible=!String.IsNullOrEmpty(plan.job);
            cancelJob.Enabled=true;status.Width=cancelJob.Left-status.Left-8;
            Bridge.Progress=delegate(string msg){BeginInvoke((Action)delegate{
                if(msg.StartsWith("Committing"))cancelJob.Visible=false;
                if(busy&&cancelJob.Enabled)Say(msg);
            });};
            Busy(true,"Applying reviewed changes…");
            await Task.Run(()=>Bridge.Run("apply",root,new[]{plan.token}.Concat(args).ToArray()));
            await Scan(focus,"Changes applied. Start game.exe normally.");
        }catch(Exception ex){error=ex.Message;}
        finally{Bridge.Progress=null;cancelJob.Visible=false;status.Width=play.Right-status.Left;Busy(false);}
        if(error!=null){await Scan(focus,null);Say(error,true);}
    }
    async Task ContextAction(){
        var p=Selected;if(p==null||busy)return;
        if(p.secondary=="refresh")await ReviewChange("Refresh "+p.name,p.path,"refresh",p.id);
        if(p.secondary=="settings"){
            string style=p.output=="smooth"?"pixel":"smooth";
            await ReviewChange("Switch to "+style+" text",p.path,"settings",p.id,style);
        }
    }
    async Task Change(){
        var p=Selected;if(p==null||busy)return;
        if(p.kind=="managed")await ReviewChange((p.staged?"Disable ":"Enable ")+p.name,p.path,p.staged?"disable":"enable",p.id);
        else if(p.kind=="legacy"&&!lib.patched)await ReviewChange("Enable custom events",p.path,"enable","@events");
        else if(p.kind=="event"){
            if(!lib.patched)await ReviewChange("Enable "+p.name,p.path,"install","@events",p.path,p.resume??p.digest);
            else await Apply(p.staged?"disable":"enable","Checking event…",p.staged?"Disabled. Event support stays active.":"Enabled for the next game launch.",p.path,p.path,p.digest);
        }
    }
    async Task EventOptions(){
        if(!busy&&lib!=null)await ReviewChange(lib.patched?"Pause all events":"Enable event playback",null,lib.patched?"disable":"enable","@events");
    }
    async Task Restore(){
        if(!busy&&lib!=null&&lib.modified)await ReviewChange("Restore original GT99",null,"restore","@restore");
    }
    // A manual refresh or a different install replaces the library and retires this wait.
    async void WatchGameExit(Library observed,string folder){
        while(!IsDisposed && lib==observed && root==folder){
            await Task.Delay(1500);
            if(IsDisposed || lib!=observed || root!=folder)return;
            if(busy || !Enabled)continue;
            bool running;
            try { running=await Task.Run(()=>Bridge.Running(folder)); }
            catch(Exception){
                if(!IsDisposed && lib==observed && !busy)
                    Say("Could not check whether GT99 closed. Close the game and press F5 to refresh.",true);
                return;
            }
            if(running || IsDisposed || busy || !Enabled || lib!=observed || root!=folder)continue;
            // Recheck the installation and preserve selection before enabling any edits.
            await Scan(null,null);
            return;
        }
    }
    async Task Launch(){
        if(busy)return;
        Busy(true,"Verifying GT99…");
        string error=null;
        try{
            await Task.Run(()=>Bridge.Run("play",root));
            lib.PauseForGame();
            WatchGameExit(lib,root);
            Say(lib.issue);
        } catch(Exception e){error=e.Message;}
        if(error!=null){await Scan(null,null);Say(error,true);}
        Busy(false);
    }
    async void Details(object sender,EventArgs args){
        var p=Selected;
        string text=lastError??"";
        if(lib!=null)text+="\n\nGT99 0.9.3   /   "+lib.version+"\n"+root+"\ngame.exe   SHA-256\n"+lib.digest+
            (lib.earlier?"\n\nExisting support can keep playing compatible events. For championship rules, restore original, then review the patch on a paused page or external JSON. Keep EVENTS intact.":"");
        if(p!=null)text+="\n\n"+p.path+"\n"+p.id+"\n"+p.reason+"\n"+p.description+"\n"+p.info+
            (p.report==null?"":"\n\nLast launch report\n"+p.report);
        if(lib!=null&&lib.patched)text+="\n\nBackup verified in EVENTS\\GT99LAB\\game.093.original";
        var runs=p==null||p.breakdown==null?new Race[0]:p.breakdown;
        string key=null;
        using(var d=new Form{Text="GT99   /   Package details",ClientSize=new Size(774,580),BackColor=Color.White,
                AutoScaleMode=AutoScaleMode.Dpi,AutoScaleDimensions=new SizeF(96,96),StartPosition=FormStartPosition.CenterParent,
                ShowInTaskbar=false,MinimizeBox=false}) {
            d.MinimumSize=new Size(632,420);FitWindow(d);
            TextAt(d,p==null?"Installation":p.name,22,12,438,38,16,Ink,true);
            var choice=Place(d,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,Font=Face(11,false),AccessibleName="Race or source information"},465,19,284,32);
            choice.Anchor=AnchorStyles.Top|AnchorStyles.Right;
            foreach(var race in runs)choice.Items.Add(race);
            choice.Items.Add("Files and last launch");
            var body=Place(d,new TextBox{Multiline=true,ReadOnly=true,ScrollBars=ScrollBars.Vertical,
                BorderStyle=BorderStyle.None,Font=new Font("Consolas",10f),BackColor=Paper,ForeColor=Ink,AccessibleName="Race details"},24,68,725,431);
            body.Anchor=AnchorStyles.Left|AnchorStyles.Top|AnchorStyles.Bottom|AnchorStyles.Right;
            var hint=TextAt(d,"",24,513,401,49,10,Slate);
            hint.Anchor=AnchorStyles.Left|AnchorStyles.Bottom|AnchorStyles.Right;
            var refine=Action(d,"Refine grid…",438,518,162,40,Accent,Ink,delegate{
                var race=choice.SelectedItem as Race;
                if(race==null)return;
                var message="Check up to 45 additional Racing Hard combinations for "+race.name+" in GT99?"+Environment.NewLine+Environment.NewLine+
                    "The manager runs an isolated measurement copy with private saves. Allow 64 MiB of temporary space. Only small numerical results are kept."+Environment.NewLine+Environment.NewLine+
                    "Review the new field before enabling. A changed field needs a new event ID if previously played.";
                if(MessageBox.Show(d,message,"Refine grid",MessageBoxButtons.OKCancel,MessageBoxIcon.Information,MessageBoxDefaultButton.Button2)==DialogResult.OK){
                    key=race.key;d.DialogResult=DialogResult.OK;
                }
            });
            var close=Action(d,"Close",614,518,135,40,Paper,Ink,delegate{d.Close();});
            refine.Anchor=close.Anchor=AnchorStyles.Bottom|AnchorStyles.Right;
            d.CancelButton=close;
            choice.SelectedIndexChanged+=delegate{
                var race=choice.SelectedItem as Race;
                body.Text=Environment.NewLine+(race==null?text:race.info).Trim().Replace("\r","").Replace("\n",Environment.NewLine).Replace(Environment.NewLine,Environment.NewLine+"  ");
                body.Select(0,0);body.ScrollToCaret();
                // Effective Visible is false until the parent dialog opens.
                bool tunable=race!=null && race.tunable;
                refine.Visible=tunable;
                refine.Enabled=tunable&&p.review!=null&&!p.staged&&lib!=null&&lib.issue==null&&!busy;
                hint.Text=race==null?"Use Ctrl+C to copy selected text.":tunable&&!refine.Enabled?"Disable this page before refining its field.":"Copy car and kit IDs into retail.ai.pins to keep specific builds.";
            };
            choice.SelectedIndex=p!=null&&(p.stale||p.kind=="blocked"||(p.report??"").StartsWith("SKIP"))?runs.Length:0;
            d.ActiveControl=choice;
            d.ShowDialog(this);
        }
        if(key!=null){
            var time=Stopwatch.StartNew();
            using(var tick=new System.Windows.Forms.Timer{Interval=1000}){
                tick.Tick+=delegate{if(busy)Say("Checking native builds and refreshing the field…   "+(int)time.Elapsed.TotalSeconds+" s");};
                tick.Start();
                await Apply("refine","Checking additional native builds…","Open Details to review the measured field before enabling.",p.path,p.path,p.review,key);
                tick.Stop();
            }
        }
    }
}
