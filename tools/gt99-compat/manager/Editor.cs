using System;
using System.Collections;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Map = System.Collections.Generic.Dictionary<string,object>;

sealed partial class Manager {
    readonly Button create, design;
    async Task Author(Pack selected) {
        if(busy || lib==null || lib.issue!=null)return;
        string saved=null;
        Busy(true,"Reading installed names and event rules…");
        try{
            var data=await Task.Run(()=>Bridge.Lookup(root));
            var page=selected==null?null:await Task.Run(()=>Editor.Read(root,selected.path));
            using(var dlg=new Editor(root,data,page)){
                dlg.ShowDialog(this);
                saved=dlg.Saved;
            }
        }catch(Exception ex){ Say(ex.Message,true); }
        finally{Busy(false);}
        if(saved!=null)await Scan(saved,File.Exists(saved)?"Source saved locally. Check Details before enabling.":"Page archived under EVENTS/.versions. Career records retained.");
        else if(lastError==null)Say("Ready");
    }

    sealed class Booklet {
        public string title,key,revision;
        public bool page;
        public List<Map> events;
    }
    sealed class Loaded {
        public string title,key,revision;
        public bool page,staged;
        public List<Map> events;
        public string[] played;
    }
    sealed class Answer {
        public string path,backup,warning;
        public Pack pack;
        public FitChoice[] choices;
    }

    sealed partial class Editor : Form {
        readonly string root;
        readonly Inventory catalog;
        readonly Dictionary<string,ContentRow> lookup;
        readonly ToolTip tips=new ToolTip{AutoPopDelay=16000, InitialDelay=300, ReshowDelay=100};
        readonly ListBox events=new ListBox();
        readonly Panel body=new Panel();
        readonly Label status,caption;
        readonly Button save,archive,copy,review,export;
        readonly TextBox pageName,folder;
        readonly Button[] tabs;
        readonly ProgressBar progress;
        Booklet book;
        bool updating,working,dirty,staged;
        string[] played=new string[0];
        int current, tab;
        readonly Dictionary<Map,int> roundSelection=new Dictionary<Map,int>();
        Pack checkedPage;
        string warning;
        public string Saved;
        Map E {get{return book.events[current];}}
        static JavaScriptSerializer Json(){return new JavaScriptSerializer{MaxJsonLength=4194304,RecursionLimit=70};}
        public static Loaded Read(string root,string file){
            return Json().Deserialize<Loaded>(Bridge.Run("author-read",root,file));
        }
        static string Code(){return Guid.NewGuid().ToString("N").Substring(0,10);}
        static string Id(){return "gtl-event-race-"+Guid.NewGuid().ToString("N").Substring(0,16);}
        static string[] Split(string s){return s.Split(new[]{',','\r','\n'},StringSplitOptions.RemoveEmptyEntries).Select(x=>x.Trim()).Where(x=>x!="").ToArray();}
        static object Get(Map m,string path){
            object v=m;
            foreach(string k in path.Split('.')){
                var d=v as Map;
                if(d==null || !d.TryGetValue(k,out v))return null;
            }
            return v;
        }
        static object[] Items(Map m,string path){
            var v=Get(m,path) as IEnumerable;
            return v==null ? new object[0] : v.Cast<object>().ToArray();
        }
        static List<Map> Rows(Map m,string path){return Items(m,path).Cast<Map>().ToList();}
        static string Val(Map m,string path,string fallback=""){
            object v=Get(m,path); return v==null?fallback:Convert.ToString(v,CultureInfo.InvariantCulture);
        }
        static void Set(Map m,string path,object value){
            int i=path.IndexOf('.');
            if(i<0){if(value==null)m.Remove(path);else m[path]=value;return;}
            var k=path.Substring(0,i);
            var d=Get(m,k) as Map??new Map();
            Set(d,path.Substring(i+1),value);
            if(d.Count==0)m.Remove(k);else m[k]=d;
        }
        void Set(string path,object v){
            bool fitted=path.StartsWith(Ai+".")&&Get(E,Ai)!=null;
            Set(E,path,v);
            // Clearing the last bound must never silently switch to native rivals.
            if(fitted&&Get(E,Ai)==null)Set(E,Ai,new Map());
            Changed();
        }
        static string Truncate(string s,int n){return s.Length<=n?s:s.Substring(0,n);}
        static Map NewEvent(int n) {
            return new Map{{"version",1},{"id",Id()},{"name","Race "+n},{"format","single"},
                {"opponents",new Map{{"level","b"},{"pace_s",new[]{110,125}},{"grid",6},{"apart",true}}},
                {"pays",new[]{3000,1500,900,600,300,150}},{"races",new List<Map>()}};
        }
        static Booklet Blank(){return new Booklet{title="Club Racing",page=true,key="cup-"+Code(),events=new List<Map>{NewEvent(1)}};}
        void UpdateStatus(string message,bool error=false){
            status.Text=message;status.ForeColor=error?Red:Teal;tips.SetToolTip(status,message);
        }
        void Changed(){
            if(updating)return;
            dirty=true;checkedPage=null;warning=null;
            if(tab==5){tab=0;Render();}
            UpdateStatus("Unsaved   /   Review to check the page against installed content.");
        }
        static bool Confirm(IWin32Window owner,string msg){
            return MessageBox.Show(owner,msg,"GT99   /   Event Editor",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.Yes;
        }
        bool CanLeave(){return !dirty||Confirm(this,"Discard the unsaved changes to this page?");}
        void Fail(Exception ex){
            UpdateStatus(ex.Message,true);
            MessageBox.Show(this,ex.Message,"Check this page",MessageBoxButtons.OK,MessageBoxIcon.Warning);
        }
        void Wait(bool value,string note){
            working=value;UseWaitCursor=value;progress.Visible=value;
            foreach(Control c in Controls)if(c!=progress&&c!=status)c.Enabled=!value;
            if(!value)Availability();
            if(note!=null)UpdateStatus(note);
        }
        void Availability(){
            save.Enabled=!staged;
            archive.Enabled=!staged&&book.revision!=null;
            folder.ReadOnly=book.revision!=null;
            pageName.ReadOnly=!book.page;
        }
        Button Btn(Control p,string name,string text,int x,int y,int w,EventHandler handler,bool primary=false){
            var b=Action(p,text,x,y,w,34,primary?Accent:Paper,Ink,handler);b.Name=name;b.AccessibleName=text;return b;
        }
        public Editor(string dir,Inventory data,Loaded opened){
            root=dir;catalog=data;lookup=data.rows.GroupBy(r=>r.id).ToDictionary(g=>g.Key,g=>g.First());
            SuspendLayout();AutoScaleDimensions=new SizeF(96,96);AutoScaleMode=AutoScaleMode.Dpi;
            Text="GT99   /   Event Editor";StartPosition=FormStartPosition.CenterParent;ShowInTaskbar=false;
            ClientSize=new Size(1096,688);Font=Face(10,false);BackColor=Paper;KeyPreview=true;AutoScroll=true;
            var head=Place(this,new Panel{BackColor=Ink},0,0,1096,66);head.Paint+=Stripes;
            TextAt(head,"GT99",83,9,90,46,21,Color.White,true);
            TextAt(head,"EVENT EDITOR",179,11,190,44,13,Accent,true);
            Btn(head,"open","Open YAML",486,16,124,Open);
            copy=Btn(head,"copyPage","Copy page",621,16,121,delegate{CopyPage();});
            export=Btn(head,"export","Export YAML",753,16,133,delegate{ExportFolder();});
            save=Btn(head,"save","Save to Events",897,16,178,async delegate{await Run("save");},true);
            tips.SetToolTip(save,"Ctrl+S   ·   Save the checked source to EVENTS. Enabling is a separate decision.");
            tips.SetToolTip(copy,"Make a new page with fresh IDs and redirect its internal unlocks. The original is retained.");
            var side=Place(this,new Panel{BackColor=Color.White},18,83,258,529);
            TextAt(side,"PAGE NAME",15,9,220,21,9,Teal,true);
            pageName=Place(side,new TextBox{Name="page",AccessibleName="Page name",MaxLength=24,Font=Face(12,true)},15,34,228,30);
            pageName.TextChanged+=delegate{if(!updating&&book.page){book.title=pageName.Text;Changed();}};
            TextAt(side,"Source folder or file",15,69,223,22,9,Slate);
            folder=Place(side,new TextBox{Name="key",AccessibleName="Stable folder or file name",MaxLength=96},15,95,228,27);
            folder.TextChanged+=delegate{if(!updating){book.key=folder.Text;Changed();}};
            tips.SetToolTip(folder,"Part of page identity. Keep this unchanged when sharing or updating a page.");
            caption=TextAt(side,"EVENTS",15,133,225,25,9,Teal,true);
            Place(side,events,9,163,240,195);events.IntegralHeight=false;events.Height=195;
            events.BorderStyle=BorderStyle.None;events.DrawMode=DrawMode.OwnerDrawFixed;events.ItemHeight=45;
            events.Name="events";events.AccessibleName="Events in page order";
            events.DrawItem+=PaintEvent;
            events.SelectedIndexChanged+=delegate{if(!updating&&events.SelectedIndex>=0){current=events.SelectedIndex;Render();}};
            Btn(side,"add","+ Race",14,368,105,delegate{Add(false);});
            Btn(side,"duplicate","Duplicate",127,368,116,delegate{Add(true);});
            Btn(side,"up","↑",14,410,46,delegate{MoveEvent(-1);}).AccessibleName="Move event up";
            Btn(side,"down","↓",67,410,46,delegate{MoveEvent(1);}).AccessibleName="Move event down";
            Btn(side,"remove","Remove",127,410,116,delegate{RemoveEvent();});
            archive=Btn(side,"archive","Archive page",14,478,229,async delegate{await Run("archive");});
            tips.SetToolTip(archive,"Move the disabled installed source into EVENTS/.versions. Keep career history.");
            string[] names={"Race","Player entry","Rivals","Grid pins","Rewards","Review"};
            int[] widths={96,150,116,124,137,129};
            tabs=new Button[names.Length];int x=292;
            for(int i=0;i<names.Length;i++){
                int t=i;tabs[i]=Btn(this,"tab"+i,names[i],x,83,widths[i],async delegate{
                    if(t==5&&checkedPage==null)await Run("check");else{tab=t;Render();}
                }); x+=widths[i]+6;
            }
            Place(this,body,292,118,786,494);body.BackColor=Color.White;body.AutoScroll=true;
            status=TextAt(this,"",19,620,756,55,10,Teal,true);
            review=Btn(this,"review","Review page",783,631,161,async delegate{await Run("check");},true);
            Btn(this,"close","Close",954,631,124,delegate{Close();});
            progress=Place(this,new ProgressBar{Style=ProgressBarStyle.Marquee,Visible=false},0,682,1096,5);
            KeyDown+=async delegate(object s,KeyEventArgs e){
                if(working||!e.Control)return;
                if(e.KeyCode==Keys.S&&save.Enabled){e.SuppressKeyPress=true;await Run("save");}
                else if(e.KeyCode==Keys.Enter){e.SuppressKeyPress=true;await Run("check");}
            };
            FormClosing+=delegate(object s,FormClosingEventArgs e){if(working||!CanLeave())e.Cancel=true;};
            FitWindow(this);
            Load+=delegate{events.ItemHeight=(int)Math.Round(45*head.Width/1096.0);};
            LoadBook(opened);ResumeLayout();
            if(data.issues.Length>0)UpdateStatus(String.Join("  /  ",data.issues),true);
        }
        void PaintEvent(object s,DrawItemEventArgs a){
            if(a.Index<0||a.Index>=book.events.Count)return;
            var e=book.events[a.Index];var b=a.Bounds;bool focus=(a.State&DrawItemState.Selected)!=0;
            using(var brush=new SolidBrush(focus?Mint:Color.White))a.Graphics.FillRectangle(brush,b);
            var text=(a.Index+1).ToString("00")+"   "+Val(e,"name");
            var r=new Rectangle(b.X+7,b.Y+2,b.Width-14,b.Height/2);
            TextRenderer.DrawText(a.Graphics,text,Font,r,Ink,TextFormatFlags.EndEllipsis|TextFormatFlags.VerticalCenter|TextFormatFlags.NoPrefix);
            r.Offset(0,b.Height/2-2);
            TextRenderer.DrawText(a.Graphics,(Val(e,"format")!="series"?"Sprint":Items(e,"races").Length<2?"Draft cup":Items(e,"races").Length+" rounds")+"   /   "+Val(e,"opponents.grid","6")+" cars"+(played.Contains(Val(e,"id"))?"   /   used":""),caption.Font,r,Teal,TextFormatFlags.Left|TextFormatFlags.NoPrefix);
        }
        void LoadBook(Loaded data){
            roundSelection.Clear();
            if(data!=null){
                foreach(var m in data.events)CheckShape(m);
                book=new Booklet{key=data.key,page=data.page,revision=data.revision,title=data.title,events=data.events};
            }else book=Blank();
            played=data==null?new string[0]:data.played;staged=data!=null&&data.staged;
            current=tab=0;dirty=false;checkedPage=null;warning=null;
            Sync();
            UpdateStatus(staged?"Enabled or paused. Export or copy here. Disable before replacing the installed page.":
                played.Length>0?"Used event IDs are protected. Choose Copy page for independent progress.":
                data==null?"Start with a name and a circuit. Ctrl+Enter checks every event.":"Shared values expanded. Export writes fresh YAML without comments. The original stays available.");
        }
        void Sync(){
            updating=true;
            pageName.Text=book.title;folder.Text=book.key;
            events.BeginUpdate();events.Items.Clear();
            foreach(var e in book.events)events.Items.Add(e);
            events.SelectedIndex=current;events.EndUpdate();
            caption.Text="EVENTS    "+book.events.Count+" / 12";
            Availability();updating=false;Render();
        }
        void Render(){
            if(tab==5&&checkedPage==null)tab=0;
            updating=true;body.SuspendLayout();
            try{
                while(body.Controls.Count>0)body.Controls[0].Dispose();
                body.AutoScrollPosition=Point.Empty;
                for(int i=0;i<tabs.Length;i++){tabs[i].BackColor=i==tab?Ink:Color.White;tabs[i].ForeColor=i==tab?Color.White:Slate;}
                switch(tab){case 0:RaceForm();break;case 1:Player();break;case 2:Rivals();break;case 3:Pins();break;case 4:Rewards();break;case 5:Review();break;}
                // Tabs created after Load missed the form's initial DPI pass.
                float scale=body.Width/786f;
                if(IsHandleCreated && scale!=1f)
                    foreach(Control child in body.Controls)child.Scale(new SizeF(scale,scale));
                events.Invalidate();
            }finally{body.ResumeLayout();updating=false;}
        }

        void Redirect(string old,string id){
            foreach(var m in book.events)foreach(var gate in new[]{"retail.requires_win","retail.requires_finish"})
                if(Val(m,gate)==old)Set(m,gate,id);
        }
        void CopyPage(){
            if(!Confirm(this,"Create an independent page from these edits? All events get new IDs. The old installed source stays unchanged."))return;
            foreach(var m in book.events){
                string old=Val(m,"id"),id=Id();m["id"]=id;Redirect(old,id);
            }
            book.page=true;book.key="cup-"+Code();book.title=Truncate(book.title,19)+" Copy";
            book.revision=null;staged=false;played=new string[0];tab=0;Changed();Sync();
        }
        void Add(bool duplicate){
            if(!book.page){UpdateStatus("Use Copy page to expand a single file into a new page.",true);return;}
            if(book.events.Count>=12){UpdateStatus("A page holds at most twelve events.",true);return;}
            var m=duplicate?Json().Deserialize<Map>(Json().Serialize(E)):NewEvent(book.events.Count+1);
            if(duplicate){m["id"]=Id();m["name"]=Truncate(Val(m,"name"),43)+" Copy";}
            current=duplicate?current+1:book.events.Count;
            book.events.Insert(current,m);tab=0;Changed();Sync();
        }
        string GateOf(Map m){return Val(m,"retail.requires_win",Val(m,"retail.requires_finish"));}
        void MoveEvent(int offset){
            int n=current+offset;if(n<0||n>=book.events.Count)return;
            var before=book.events.ToList();var m=E;
            book.events.RemoveAt(current);book.events.Insert(n,m);
            var ids=new HashSet<string>();
            foreach(var r in book.events){
                string gate=GateOf(r);
                if(gate!=""&&!ids.Contains(gate)){
                    book.events=before;UpdateStatus("Move blocked. Keep "+Val(r,"name")+" after its prerequisite.",true);return;
                }
                ids.Add(Val(r,"id"));
            }
            current=n;tab=0;Changed();Sync();
        }
        void RemoveEvent(){
            if(book.events.Count==1){UpdateStatus("Keep at least one race. Archive moves a whole installed page out of Events.",true);return;}
            var link=book.events.FirstOrDefault(m=>GateOf(m)==Val(E,"id"));
            if(link!=null){UpdateStatus("Remove the prerequisite in "+Val(link,"name")+" first.",true);return;}
            if(!Confirm(this,"Remove "+Val(E,"name")+" from this draft? Existing career history will stay."))return;
            book.events.RemoveAt(current);current=Math.Min(current,book.events.Count-1);tab=0;Changed();Sync();
        }
        static void CheckShape(Map e){
            foreach(var r in Rows(e,"races"))
                if(Items(r,"courses").Length!=1||r.Keys.Any(k=>k!="laps"&&k!="courses"))
                    throw new InvalidDataException("The editor needs one course and a lap count per round. This source is unchanged.");
            if(Val(e,"opponents.apart")=="False"||Val(e,"format")=="endurance"||
                Items(e,"prize.cars").Length>1 || Get(e,"stock")!=null || Get(e,"rivals_not")!=null ||
                (Get(e,"retail.requires_win")!=null && Get(e,"retail.requires_finish")!=null))
                throw new InvalidDataException("Unsupported rules or multiple prizes. Open the YAML source to resolve these first.");
        }
        async void Open(object sender,EventArgs args){
            using(var fd=new OpenFileDialog{Title="Open a sprint or page.yaml",Filter="Events|*.yaml;*.yml"}){
                if(fd.ShowDialog(this)!=DialogResult.OK||!CanLeave())return;
                await LoadSource(fd.FileName);
            }
        }
        async Task LoadSource(string path){
            Wait(true,"Reading and checking native YAML…");
            try{var data=await Task.Run(()=>Read(root,path));LoadBook(data);}
            catch(Exception e){Fail(e);}finally{Wait(false,null);}
        }
        async void ExportFolder(){
            using(var dlg=new FolderBrowserDialog{Description="Choose the parent folder for your YAML. Existing files will stay untouched."}){
                if(dlg.ShowDialog(this)==DialogResult.OK)await Run("export",dlg.SelectedPath);
            }
        }
        Answer Request(string action,string arg,string input){
            string file=Path.GetTempFileName();
            try{
                File.WriteAllText(file,input);
                string result=arg==null?Bridge.Run("author-"+action,root,file):Bridge.Run("author-"+action,root,file,arg);
                return Json().Deserialize<Answer>(result);
            }finally{try{File.Delete(file);}catch(IOException){}}
        }
        async Task Run(string mode,string extra=null){
            if(working)return;
            bool finish=false;
            try{
                if(mode=="save"&&book.revision!=null&&!Confirm(this,"Replace this disabled source? Defaults will expand into each event and comments will be removed. The original is kept under EVENTS\\.versions. Career progress is unchanged."))return;
                if(mode=="archive"&&!Confirm(this,"Archive the installed source in EVENTS\\.versions? Unsaved changes will be discarded. Career progress is retained."))return;
                if(mode=="refine"&&!Confirm(this,"Try up to 45 combinations using the native evaluator? Allow 64 MiB temporary space. This may change the selected field. No original save is used."))return;
                if(mode!="archive"){
                    foreach(var m in book.events){
                        if(Items(m,"races").Length==0)throw new Exception(Val(m,"name")+" needs a circuit. Choose Race → Add round.");
                        if(Get(m,Ai)!=null&&Get(m,Ai+".ps")==null&&Get(m,Ai+".kg")==null)
                            throw new Exception(Val(m,"name")+" needs a PS or kg range. Choose GT99 selection for native rivals.");
                        if(Val(m,"format")=="series"&&Items(m,"races").Length<2)throw new Exception(Val(m,"name")+" needs Round 2. Add a circuit in Race, or use Grid pins → Preview grid while drafting.");
                    }
                }
                var input=Json().Serialize(book);
                Wait(true,mode=="refine"?"Checking candidate kits with the native evaluator…":"Checking event rules, courses and fitted rivals…");
                var result=await Task.Run(()=>Request(mode,extra,input));
                if(mode=="export"){UpdateStatus("YAML exported   /   "+result.path);return;}
                if(mode=="archive"||mode=="save"){
                    dirty=false;Saved=result.path;finish=true;
                }else{
                    checkedPage=result.pack;warning=staged?"Already staged. Disable before saving over the installed page.":result.warning;tab=5;Render();
                    UpdateStatus(warning??"Page checked. Save to Events for review and approval, or export the YAML.",warning!=null);
                }
            }catch(Exception e){
                Exception problem=e;
                var issue=System.Text.RegularExpressions.Regex.Match(e.Message,@"^(gtl-event-[a-z0-9-]+): Round ([0-9]{1,2})[: ]");
                if(issue.Success){
                    int n=book.events.FindIndex(m=>Val(m,"id")==issue.Groups[1].Value);
                    int round=Int32.Parse(issue.Groups[2].Value);
                    if(n>=0 && round>0 && round<=Rows(book.events[n],"races").Count){
                        current=n;roundSelection[E]=round-1;tab=0;Sync();
                        problem=new InvalidDataException(Val(E,"name")+" · "+e.Message.Substring(issue.Groups[1].Length+2));
                    }
                }
                Fail(problem);
            }
            finally{Wait(false,null);}
            if(finish)Close();
        }
        string FitName(FitChoice item){
            ContentRow car;
            return lookup.TryGetValue(item.car,out car)?car.name.Split(new[]{"    /  "},StringSplitOptions.None)[0]:item.car;
        }
        void Review(){
            var row=checkedPage.breakdown[current];
            var fits=row.choices??new FitChoice[0];
            Title("Review   /   "+row.name,warning??(fits.Length>0?"All events compiled. Select a rival to see the exact kit, then pin it to preserve this choice.":"All events compiled. The game selects the rivals for this race."));
            var text=Place(body,new TextBox{Name="report",AccessibleName="Compiled race details",ReadOnly=true,BackColor=Paper,
                Font=new Font("Consolas",10),Multiline=true,BorderStyle=BorderStyle.None,ScrollBars=ScrollBars.Vertical},22,85,737,fits.Length>0?110:328);
            text.Text=row.info.Replace("\n","\r\n");text.Select(0,0);
            var refine=Btn(body,"refine","Refine grid…",22,434,150,async delegate{await Run("refine",Val(E,"id"));});
            bool canRefine=row.tunable&&!staged&&!played.Contains(Val(E,"id"));
            refine.Enabled=canRefine;
            tips.SetToolTip(refine,"Optional native measurements. Use an unplayed, disabled Racing Hard field.");
            if(fits.Length==0){
                TextAt(body,"GT99 selects the rivals in game.",190,432,550,35,10,Teal);
                return;
            }
            var table=Place(body,new ListView{Name="measured",AccessibleName="Measured grid",View=View.Details,
                BorderStyle=BorderStyle.FixedSingle,FullRowSelect=true,HideSelection=false,MultiSelect=false,
                HeaderStyle=ColumnHeaderStyle.Nonclickable,ShowItemToolTips=true},22,201,737,183);
            string[] columns={"Slot","Model","Body","PS","kg","Tyres","Pin"};
            int[] widths={49,320,77,57,63,92,45};
            for(int i=0;i<columns.Length;i++)table.Columns.Add(columns[i],widths[i]);
            int slot=0;
            foreach(var item in fits){
                string model=FitName(item);
                var line=new ListViewItem(new[]{(++slot).ToString("00"),model,item.car==item.body?"Base":"RM",
                    item.ps.ToString(),item.kg.ToString(),item.tyre.Replace('_',' '),item.pinned?"Yes":""});
                line.BackColor=slot%2==0?Paper:Color.White;
                line.ToolTipText=item.car+"   →   "+item.body+"    /    "+item.kit;
                table.Items.Add(line);
            }
            var desc=TextAt(body,"Select a row to pin a kit.",22,387,738,34,9,Slate);
            var pick=Btn(body,"pinFit","Pin selected kit",183,434,171,delegate{
                if(table.SelectedIndices.Count==0)return;
                int n=table.SelectedIndices[0];var r=fits[n];
                var pins=Rows(E,Ai+".pins").Where(p=>Val(p,"slot")!=(n+1).ToString()).ToList();
                pins.Add(new Map{{"slot",n+1},{"car",r.car},{"kit",r.kit}});
                Set(Ai+".pins",pins);tab=3;Render();
                ((ListBox)body.Controls["slots"]).SelectedIndex=n;
            });
            pick.Enabled=false;
            table.SelectedIndexChanged+=delegate{
                pick.Enabled=table.SelectedIndices.Count!=0;
                if(!pick.Enabled)return;
                var r=fits[table.SelectedIndices[0]];
                desc.Text=r.car+"   →   "+r.body+"     /     "+r.kit;
            };
            table.Items[0].Selected=true;
            desc.Text=fits[0].car+"   →   "+fits[0].body+"     /     "+fits[0].kit;
            TextAt(body,canRefine?"Optional native check for Racing Hard builds.":"Refine needs unused, disabled Racing Hard builds.",372,423,385,51,9,Slate);
        }
    }
}
