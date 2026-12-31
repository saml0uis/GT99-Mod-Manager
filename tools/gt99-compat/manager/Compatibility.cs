using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

sealed partial class Manager {
    readonly Button adapt;
    sealed class Hint { public string id,why; }
    sealed class Reference {
        public string path,role,kind,id,kit,context,issue;
        public string @event;
        public Hint[] hints;
    }
    sealed class Report {
        public string revision,title;
        public string[] games;
        public Reference[] rows;
    }
    sealed class Proposal {
        public string revision,title,seed,approved;
        public Dictionary<string,string> edits=new Dictionary<string,string>();
    }
    sealed class Decision {
        public string token,path;
        public string[] summary;
        public Pack pack;
    }
    async Task Adapt(string file,string failure){
        string saved=null;
        Busy(true,"Checking every circuit, car, game and pinned build…");
        try{
            var report=await Task.Run(()=>AdaptPage.Json().Deserialize<Report>(Bridge.Run("author-scan",root,file)));
            var catalog=await Task.Run(()=>Bridge.Lookup(root));
            using(var dlg=new AdaptPage(root,file,report,catalog,failure)){
                dlg.ShowDialog(this);
                saved=dlg.Saved;
            }
        }catch(Exception ex){
            Busy(false);
            Say(ex.Message,true);
            MessageBox.Show(this,ex.Message,"Cannot read this event source",MessageBoxButtons.OK,MessageBoxIcon.Warning);
            return;
        }
        if(saved==null){
            Busy(false);
            Say("Original files unchanged. No adapted page installed.");
        }else await Scan(saved,"Adapted YAML saved separately. Review the new page before enabling.");
    }

    sealed class AdaptPage:Form {
        readonly string root,file;
        readonly Report report;
        readonly Proposal request;
        readonly Inventory catalog;
        readonly Dictionary<string,ContentRow> installed;
        readonly ToolTip tips=new ToolTip{AutoPopDelay=22000,InitialDelay=250};
        readonly ListView refs,choices;
        readonly TextBox query,pageName;
        readonly CheckBox pending;
        readonly Panel edit,preview,header;
        readonly Label note,reason,rule,count,selected,scope;
        readonly Button replace,undo,release,review,cancel,back,save,export;
        readonly TextBox changes,summary;
        readonly ComboBox races;
        readonly ProgressBar progress;
        Decision answer;
        bool working,updating;
        public string Saved;
        public static JavaScriptSerializer Json(){return new JavaScriptSerializer{MaxJsonLength=12<<20,RecursionLimit=70};}
        Reference Active {get{return refs.SelectedItems.Count==0?null:(Reference)refs.SelectedItems[0].Tag;}}
        ContentRow Candidate {get{return choices.SelectedItems.Count==0?null:(ContentRow)choices.SelectedItems[0].Tag;}}
        static ListView Table(Control parent,string name,int x,int y,int w,int h,string[] labels,int[] widths){
            var view=Place(parent,new ListView{Name=name,AccessibleName=name,FullRowSelect=true,HideSelection=false,
                View=View.Details,HeaderStyle=ColumnHeaderStyle.Nonclickable,MultiSelect=false,ShowItemToolTips=true,
                BorderStyle=BorderStyle.FixedSingle},x,y,w,h);
            for(int i=0;i<labels.Length;i++)view.Columns.Add(labels[i],widths[i]);
            return view;
        }
        static TextBox ReportText(Control parent,string name,int x,int y,int w,int h){
            return Place(parent,new TextBox{ReadOnly=true,Multiline=true,ScrollBars=ScrollBars.Vertical,
                Name=name,AccessibleName=name,BackColor=Paper,BorderStyle=BorderStyle.None,Font=Face(10,false)},x,y,w,h);
        }
        public AdaptPage(string game,string source,Report scan,Inventory inventory,string failure){
            root=game;file=source;report=scan;catalog=inventory;
            installed=catalog.rows.GroupBy(r=>r.id).ToDictionary(g=>g.Key,g=>g.First());
            request=new Proposal{revision=report.revision,seed=Guid.NewGuid().ToString("N")};
            SuspendLayout();AutoScaleDimensions=new SizeF(96,96);AutoScaleMode=AutoScaleMode.Dpi;
            Text="GT99   /   Pack compatibility";StartPosition=FormStartPosition.CenterParent;
            ClientSize=new Size(1124,710);Font=Face(10,false);BackColor=Paper;AutoScroll=true;ShowInTaskbar=false;
            header=Place(this,new Panel{BackColor=Ink},0,0,1124,75);header.Paint+=Stripes;
            TextAt(header,"Adapt a copy",83,8,328,36,18,Color.White,true);
            TextAt(header,report.title+"     /     "+String.Join(" + ",report.games).ToUpperInvariant()+" installed",85,42,460,26,10,Accent);
            TextAt(header,"New page name",625,22,152,30,10,Color.White,true);
            pageName=Place(header,new TextBox{Name="page",AccessibleName="New page name",MaxLength=24,Font=Face(12,true),
                Text=scan.title.Substring(0,Math.Min(15,scan.title.Length)).TrimEnd()+" Local "+request.seed.Substring(0,2)},774,22,327,32);
            edit=Place(this,new Panel{BackColor=Color.White},17,91,1090,535);
            count=TextAt(edit,"",15,10,363,30,12,Ink,true);
            pending=Place(edit,new CheckBox{Text="Only unresolved",Name="pending",Checked=report.rows.Any(r=>r.issue!=null)},400,10,151,29);
            refs=Table(edit,"References",15,48,540,363,new[]{"Event","Use","Source","Choice"},new[]{138,120,130,128});
            reason=TextAt(edit,"",16,414,531,59,10,Amber,true);
            rule=TextAt(edit,"",16,470,530,60,9,Slate);
            Place(edit,new Panel{BackColor=Paper},567,12,2,509);
            scope=TextAt(edit,"Select a reference",584,10,491,31,12,Ink,true);
            query=Place(edit,new TextBox{Name="search",AccessibleName="Search installed name, ID, class or layout",Font=Face(11,false)},585,49,488,31);
            tips.SetToolTip(query,"Search by model name, circuit, title or installed ID. Suggestions are never applied automatically.");
            choices=Table(edit,"Installed choices",585,87,489,246,new[]{"Installed ID","Name and recommendation"},new[]{141,324});
            selected=TextAt(edit,"Search by name or ID. Review checks each choice.",586,336,485,65,9.5f,Slate);
            replace=Action(edit,"Use selection",585,409,180,36,Accent,Ink,delegate{Choose();});
            replace.Name="replace";
            release=Action(edit,"Remove pin",775,409,144,36,Paper,Ink,delegate{ApplyChoice("@auto");});
            release.Name="release";
            undo=Action(edit,"Undo",929,409,144,36,Paper,Ink,delegate{ApplyChoice(null);});
            undo.Name="undo";
            TextAt(edit,"Suggestions are hints. Check variants and layouts. Review rebuilds every fitted grid using this installation.",585,459,489,62,10,Teal,true);
            preview=Place(this,new Panel{BackColor=Color.White,Visible=false},17,91,1090,535);
            TextAt(preview,"Confirm replacements",19,10,452,40,15,Ink,true);
            changes=ReportText(preview,"Changes",20,63,520,408);
            races=Place(preview,new ComboBox{Name="races",AccessibleName="Recalculated events",DropDownStyle=ComboBoxStyle.DropDownList},558,19,512,30);
            summary=ReportText(preview,"Solved event",558,63,512,408);
            TextAt(preview,"Proposed copy only. Original YAML, active playback and earned results stay unchanged. New opponents can differ.",20,479,1050,43,10,Teal,true);
            note=TextAt(this,"",19,634,516,62,10,Slate,true);
            review=Action(this,"Check adapted page",872,649,235,39,Accent,Ink,async delegate{await Act("adapt",null);});
            review.Name="review";
            cancel=Action(this,"Cancel",737,649,122,39,Color.White,Ink,delegate{Close();});
            cancel.Name="cancel";
            back=Action(this,"Back",542,649,111,39,Color.White,Ink,delegate{Stage(false);});
            back.Name="back";
            export=Action(this,"Export YAML…",666,649,170,39,Color.White,Ink,async delegate{
                using(var dlg=new FolderBrowserDialog{Description="Choose a sharing folder outside GT99 and the original page."}){
                    if(dlg.ShowDialog(this)==DialogResult.OK)await Act("share",dlg.SelectedPath);
                }
            });
            save=Action(this,"Save copy to Events",849,649,258,39,Accent,Ink,async delegate{await Act("copy",null);});
            save.Name="save";
            progress=Place(this,new ProgressBar{Style=ProgressBarStyle.Marquee,Visible=false},0,705,1124,5);
            FormClosing+=delegate(object s,FormClosingEventArgs e){if(working)e.Cancel=true;};
            refs.SelectedIndexChanged+=delegate{if(!updating)ShowRef();};
            query.TextChanged+=delegate{if(!updating)Filter();};
            choices.SelectedIndexChanged+=delegate{if(!updating)Describe();};
            choices.DoubleClick+=delegate{if(replace.Enabled)Choose();};
            pending.CheckedChanged+=delegate{if(!updating)RefreshList(0);};
            pageName.TextChanged+=delegate{Buttons();};
            races.SelectedIndexChanged+=delegate{
                var race=races.SelectedItem as Race;
                if(race!=null)summary.Text=race.info.Replace("\n","\r\n");
            };
            FitWindow(this);
            Shown+=delegate{
                Stage(false);RefreshList(0);
                if(failure!=null&&!report.rows.Any(r=>r.issue!=null))Say(failure,true);
            };
            ResumeLayout();
        }
        void Say(string message,bool bad=false){
            note.Text=message;note.ForeColor=bad?Red:Teal;tips.SetToolTip(note,message);
        }
        void Stage(bool checkedCopy){
            edit.Visible=review.Visible=cancel.Visible=!checkedCopy;
            preview.Visible=back.Visible=export.Visible=save.Visible=checkedCopy;
            pageName.ReadOnly=checkedCopy;
            if(!checkedCopy){
                answer=null;request.approved=null;Buttons();
                Say("Choose replacements explicitly. Uncheck Only unresolved to inspect or change any other reference.");
            }
        }
        int Remaining(){return report.rows.Count(r=>r.issue!=null&&!request.edits.ContainsKey(r.path));}
        void Buttons(){
            int left=Remaining();
            count.Text=left+" unresolved    /    "+request.edits.Count+" changes";
            review.Enabled=!working&&left==0&&request.edits.Count>0&&!String.IsNullOrWhiteSpace(pageName.Text);
        }
        string Target(Reference r){
            string v;if(!request.edits.TryGetValue(r.path,out v))return r.issue==null?"Keep":"Choose…";
            return v=="@auto"?"Automatic":v;
        }
        void RefreshList(int focus){
            updating=true;refs.BeginUpdate();refs.Items.Clear();
            if(Remaining()==0)pending.Checked=false;
            foreach(var r in report.rows){
                bool changed=request.edits.ContainsKey(r.path),missing=r.issue!=null&&!changed;
                if(pending.Checked&&!missing)continue;
                var item=new ListViewItem(new[]{r.@event,r.role,r.id,Target(r)}){
                    Tag=r,ToolTipText=r.@event+"   /   "+r.role+"   /   "+r.id+"   →   "+Target(r)+"\n"+r.issue,
                    ForeColor=missing?Amber:changed?Teal:Slate,BackColor=missing?Color.FromArgb(255,246,224):changed?Mint:Color.White};
                refs.Items.Add(item);
            }
            if(refs.Items.Count>0){
                var first=refs.Items[Math.Min(focus,refs.Items.Count-1)];
                first.Selected=true;first.Focused=true;first.EnsureVisible();
            }
            refs.EndUpdate();updating=false;Buttons();ShowRef();
        }
        void ShowRef(){
            var r=Active;
            if(r==null){replace.Enabled=release.Enabled=undo.Enabled=false;choices.Items.Clear();return;}
            reason.Text=r.@event+"   /   "+r.role+"   /   "+r.id+"\n"+(r.issue??"Available. Keep unless you need to change it.");
            tips.SetToolTip(reason,reason.Text);
            reason.ForeColor=r.issue==null?Teal:Amber;
            rule.Text=r.context+(r.kit==null?"":"   Kit "+r.kit);tips.SetToolTip(rule,rule.Text);
            scope.Text=r.kind=="title"?"Choose a rival game":r.kind=="track"?"Search circuits by name or ID":"Search cars by name, class or ID";
            undo.Enabled=request.edits.ContainsKey(r.path);release.Visible=release.Enabled=r.kind=="pin";
            updating=true;query.Text="";updating=false;Filter();
        }
        string HintOf(Reference r,ContentRow item){
            if(r.kind=="title")return "Map to installed "+item.id.ToUpperInvariant();
            return r.hints.Where(h=>h.id==item.id).Select(h=>h.why).FirstOrDefault()??"Manual choice · checked on review";
        }
        void Filter(){
            var r=Active;if(r==null)return;
            var tokens=query.Text.Split(new[]{' '},StringSplitOptions.RemoveEmptyEntries);
            var items=r.kind=="title"?report.games.Select(g=>new ContentRow{id=g,name=g.ToUpperInvariant()}):
                catalog.rows.Where(c=>c.kind==(r.kind=="track"?"courses":"cars"));
            var ordered=items.Where(c=>c.id!=r.id||r.kit!=null).Where(c=>tokens.All(s=>c.ToString().IndexOf(s,StringComparison.OrdinalIgnoreCase)>=0))
                .Select(c=>new {row=c,rank=Array.FindIndex(r.hints,h=>h.id==c.id)})
                // Prefer a matching track code within the related list. This says
                // nothing about geometry and never applies a choice on its own.
                .OrderByDescending(x=>x.rank>=0&&r.kind=="track"&&r.id.Length>4&&x.row.id.Length>4&&
                    String.Equals(r.id.Substring(4),x.row.id.Substring(4),StringComparison.Ordinal))
                .ThenBy(x=>x.rank<0?Int32.MaxValue:x.rank).ThenBy(x=>x.row.name);
            updating=true;choices.BeginUpdate();choices.Items.Clear();
            foreach(var item in ordered){
                var c=item.row;bool hinted=item.rank>=0;
                string why=HintOf(r,c);
                choices.Items.Add(new ListViewItem(new[]{c.id,(hinted?"•  ":"")+c.name}){Tag=c,ToolTipText=c.name+"\n"+why,ForeColor=hinted?Teal:Ink});
            }
            if(choices.Items.Count!=0)choices.Items[0].Selected=true;
            choices.EndUpdate();updating=false;Describe();
        }
        void Describe(){
            var c=Candidate;var r=Active;replace.Enabled=c!=null&&r!=null;
            selected.Text=c==null||r==null?"No matching installed choices.":c.name+"\n"+HintOf(r,c);
            tips.SetToolTip(selected,selected.Text);
            replace.Text=c!=null&&r!=null&&c.id==r.id?"Release kit":"Use selection";
        }
        void Choose(){if(Candidate!=null)ApplyChoice(Candidate.id);}
        void ApplyChoice(string id){
            var r=Active;if(r==null)return;
            int index=refs.SelectedIndices[0];
            if(id!=null&&r.kind=="pin"&&(r.kit!=null||id=="@auto")){
                string detail=id=="@auto"?"Remove this opponent pin and let the solver fill its slot?":"Release "+r.kit+" and solve a local kit for "+id+"?";
                if(MessageBox.Show(this,detail+"\nThe original pack is unchanged.","Confirm pin change",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            }
            if(id==null)request.edits.Remove(r.path);else request.edits[r.path]=id;
            RefreshList(index);
            Say(Remaining()==0?"Review the proposed changes and recalculate the fitted grid.":Remaining()+" choices still required.");
        }

        Decision Resolve(string mode,string dest,string text){
            string tmp=Path.GetTempFileName();
            try{
                File.WriteAllText(tmp,text);
                var args=dest==null?new[]{file,tmp}:new[]{file,tmp,dest};
                return Json().Deserialize<Decision>(Bridge.Run("author-"+mode,root,args));
            }finally{try{File.Delete(tmp);}catch(IOException){}}
        }
        async Task Act(string mode,string dir){
            if(working)return;
            if(mode!="adapt"&&answer==null)return;
            working=true;progress.Visible=true;UseWaitCursor=true;
            foreach(Control control in Controls)if(control!=progress&&control!=note)control.Enabled=false;
            bool done=false;
            try{
                Say("Rechecking source files, fitted builds, installed content and history…");
                request.title=pageName.Text.Trim();
                var json=Json().Serialize(request);
                var result=await Task.Run(()=>Resolve(mode,dir,json));
                if(mode=="copy"){Saved=result.path;done=true;}
                else if(mode=="share"){Say("Exported   /   "+result.path);}
                else{
                    answer=result;request.approved=result.token;
                    changes.Text=String.Join("\r\n\r\n",result.summary);
                    changes.Select(0,0);
                    races.Items.Clear();races.Items.AddRange(result.pack.breakdown);races.SelectedIndex=0;
                    Stage(true);
                    Say("Checked locally. Save a separate page, then review it in Events before enabling.");
                }
            }catch(Exception ex){
                Stage(false);Say(ex.Message,true);
                MessageBox.Show(this,ex.Message+"\n\nNo changes were installed. Review the selected items or cancel.","Cannot use this combination",MessageBoxButtons.OK,MessageBoxIcon.Warning);
            }finally{
                working=false;progress.Visible=false;UseWaitCursor=false;
                foreach(Control control in Controls)if(control!=progress)control.Enabled=true;
                Buttons();
            }
            if(done)Close();
        }
    }
}
