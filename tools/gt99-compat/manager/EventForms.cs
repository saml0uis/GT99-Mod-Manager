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
    sealed partial class Editor : Form {

        void Title(string text,string help){
            TextAt(body,text,21,9,740,34,16,Ink,true);
            var l=TextAt(body,help,22,42,738,38,9.5f,warning!=null&&tab==5?Amber:Slate);
            tips.SetToolTip(l,help);
        }
        Label L(string text,int x,int y,int w,string tip=null){
            var l=TextAt(body,text,x,y,w,22,9,Slate,true);
            if(tip!=null)tips.SetToolTip(l,tip);return l;
        }
        TextBox Box(string key,string label,string value,int x,int y,int w,Action<string> changed,string tip=null){
            L(label,x,y,w,tip);
            var t=Place(body,new TextBox{Name=key,AccessibleName=label,Text=value,BorderStyle=BorderStyle.FixedSingle},x,y+24,w,27);
            if(tip!=null)tips.SetToolTip(t,tip);
            t.TextChanged+=delegate{if(!updating&&changed!=null)changed(t.Text);};
            return t;
        }
        ComboBox Choice(string key,string label,string[] values,string selected,int x,int y,int w,Action<string> changed,string tip=null,string[] labels=null){
            L(label,x,y,w,tip);
            var c=Place(body,new ComboBox{Name=key,AccessibleName=label,DropDownStyle=ComboBoxStyle.DropDownList,MaxDropDownItems=12},x,y+23,w,27);
            c.Items.AddRange(labels??values);
            c.SelectedIndex=Array.IndexOf(values,selected);
            if(c.SelectedIndex<0){c.Items.Add(selected+" (?)");c.SelectedIndex=values.Length;}
            if(tip!=null)tips.SetToolTip(c,tip);
            c.SelectedIndexChanged+=delegate{if(!updating&&c.SelectedIndex>=0&&c.SelectedIndex<values.Length)changed(values[c.SelectedIndex]);};
            return c;
        }
        void Option(string key,string label,string choices,int x,int y,int w,string note,string labels=null,string fallback=""){
            Choice(key,label,choices.Split('|'),Val(E,key,fallback),x,y,w,v=>Set(key,v==""?null:v),note,
                labels!=null?labels.Split('|'):choices.Split('|').Select(s=>s==""?"Any":s).ToArray());
        }
        static object Number(string s){
            uint n;
            if(String.IsNullOrWhiteSpace(s))return null;
            if(UInt32.TryParse(s.Trim(),NumberStyles.None,CultureInfo.InvariantCulture,out n))return n;
            return s;
        }
        TextBox Num(string path,string label,int x,int y,int w,string tip=null){
            return Box(path,label,Val(E,path),x,y,w,v=>Set(path,Number(v)),tip);
        }
        void ListField(string key,string label,int x,int y,int w,string note,bool numeric=false){
            Box(key,label,String.Join(", ",Items(E,key)),x,y,w,v=>{
                var a=Split(v);
                Set(key,a.Length==0?null:(numeric?a.Select(Number).ToArray():(object)a));
            },note);
        }
        string Lookup(string id){
            ContentRow r;return lookup.TryGetValue(id,out r)?r.name+"   ·   "+id:id+"   (unavailable)";
        }
        // List rows carry stable IDs, even for models or layouts with identical display names.
        string Pick(string kind,string title,string initial=""){
            using(var d=new Form{Text=title,StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(728,484),BackColor=Color.White,
                AutoScaleDimensions=new SizeF(96,96),AutoScaleMode=AutoScaleMode.Dpi,Font=Font,ShowInTaskbar=false,AutoScroll=true,FormBorderStyle=FormBorderStyle.FixedDialog,MinimizeBox=false,MaximizeBox=false}){
                TextAt(d,title,20,10,680,38,15,Ink,true);
                var query=Place(d,new TextBox{Name="query",AccessibleName="Search name, ID or class",Font=Face(12,false)},21,62,481,30);
                var titleFilter=Place(d,new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,AccessibleName="Game"},519,63,185,30);
                var all=catalog.rows.Where(a=>a.kind==kind).OrderBy(a=>a.name).ToArray();
                titleFilter.Items.Add("All installed games");
                titleFilter.Items.AddRange(all.Select(a=>a.id.Split('-')[0]).Distinct().OrderBy(v=>v).ToArray());titleFilter.SelectedIndex=0;
                var choices=Place(d,new ListBox{Name="matches",AccessibleName="Matching installed content",HorizontalScrollbar=true,IntegralHeight=false},21,108,683,293);
                var notice=TextAt(d,"",21,413,481,56,10,Slate);
                bool checking=false;
                var ok=Action(d,"Use selection",519,421,185,38,Accent,Ink,async delegate{
                    var item=choices.SelectedItem as ContentRow;
                    if(checking || item==null)return;
                    if(kind=="courses"){
                        checking=true;
                        query.Enabled=titleFilter.Enabled=choices.Enabled=d.Controls["pick"].Enabled=false;
                        notice.Text="Checking this layout and its racing lines…";notice.ForeColor=Teal;
                        try{await Task.Run(()=>Bridge.Run("author-course",root,item.id));}
                        catch(Exception e){
                            notice.Text=e.Message;notice.ForeColor=Red;tips.SetToolTip(notice,e.Message);
                            return;
                        }finally{
                            checking=false;
                            query.Enabled=titleFilter.Enabled=choices.Enabled=d.Controls["pick"].Enabled=true;
                        }
                    }
                    d.DialogResult=DialogResult.OK;
                });
                d.FormClosing+=delegate(object sender,FormClosingEventArgs e){if(checking)e.Cancel=true;};
                ok.Name="pick";
                EventHandler update=delegate{
                    var tokens=query.Text.Trim().Split(new[]{' '},StringSplitOptions.RemoveEmptyEntries);
                    var rows=all.Where(c=>(titleFilter.SelectedIndex==0||c.id.StartsWith(titleFilter.Text+"-"))&&
                        tokens.All(k=>c.ToString().IndexOf(k,StringComparison.OrdinalIgnoreCase)>=0)).ToArray();
                    choices.BeginUpdate();choices.Items.Clear();choices.Items.AddRange(rows);
                    ok.Enabled=rows.Length>0;
                    if(ok.Enabled)choices.SelectedIndex=Math.Max(0,Array.FindIndex(rows,c=>c.id==initial));
                    choices.EndUpdate();
                    notice.ForeColor=Slate;
                    notice.Text=rows.Length+" matches   /   "+(kind=="courses"?"Use selection checks race support for this direction.":"Search by name, ID or class.");
                    tips.SetToolTip(notice,notice.Text);
                };
                query.TextChanged+=update;titleFilter.SelectedIndexChanged+=update;update(null,null);
                choices.DoubleClick+=delegate{ok.PerformClick();};d.AcceptButton=ok;
                d.KeyDown+=delegate(object sender,KeyEventArgs a){if(a.KeyCode==Keys.Escape)d.Close();};
                d.KeyPreview=true;
                return d.ShowDialog(this)==DialogResult.OK?((ContentRow)choices.SelectedItem).id:null;
            }
        }
        void Cars(string path,string label,int x,int y,int w){
            var t=Box(path,label,String.Join(", ",Items(E,path)),x,y,w-94,v=>{
                var ids=Split(v);Set(path,ids.Length==0?null:ids);
            },"Comma-separated installed car IDs. Clear the box to remove this filter.");
            Btn(body,"choose"+path,"+ Car",x+w-86,y+19,86,delegate{
                var id=Pick("cars",label);
                if(id!=null)t.Text=String.Join(", ",Split(t.Text).Concat(new[]{id}).Distinct());
            });
        }
        void RaceForm(){
            bool series=Val(E,"format")=="series";
            var rounds=Rows(E,"races");
            Title("Race & rounds",played.Contains(Val(E,"id"))?"This ID is in launch history. Use a new ID for a gameplay change.":"Select an installed circuit for each round. Rounds run in the order shown.");
            Box("name","Event name",Val(E,"name"),22,80,325,v=>{
                Set("name",v);events.Invalidate();
                if(!book.page){book.title=v;pageName.Text=v;}
            }).MaxLength=book.page?48:24;
            Choice("format","Format",new[]{"single","series"},series?"series":"single",361,80,204,v=>{
                if(v=="single"&&(rounds.Count>1||Get(E,"points")!=null||Get(E,"title_bonus")!=null)){
                    if(!Confirm(this,"Keep only the first round and remove title points and bonus?")){Render();return;}
                    Set("races",rounds.Take(1).ToList());Set("points",null);Set("title_bonus",null);
                }
                if(v=="series"&&Get(E,"title_bonus")==null)Set("title_bonus",9000);
                if(Get(E,"prize")!=null)Set("prize.when",v=="series"?"series_win":"win");
                Set("format",v);Render();
            },"Series need 2–10 rounds and a title bonus.",new[]{"Sprint","Championship"});
            Choice("grid","Grid including player",new[]{"6","8","10","12","16"},Val(E,"opponents.grid","6"),579,80,180,
                v=>{Set("opponents.grid",Number(v));events.Invalidate();},"The grid includes your car. Pins refer only to the remaining rival slots.");
            L("Round     Laps      Circuit",22,150,544);
            var list=Place(body,new ListBox{Name="rounds",AccessibleName="Rounds",IntegralHeight=false,HorizontalScrollbar=true},22,177,562,174);
            var laps=Box("laps","Laps", "",602,153,157,v=>{});
            var replace=Btn(body,"replaceTrack","Change circuit",602,216,157,delegate{
                int n=list.SelectedIndex;if(n<0)return;
                string id=Pick("courses","Choose circuit",Items(rounds[n],"courses")[0].ToString());
                if(id==null)return;rounds[n]["courses"]=new[]{id};Set("races",rounds);Render();
            });
            var remove=Btn(body,"removeRound","Remove round",602,260,157,delegate{
                int n=list.SelectedIndex;if(n<0)return;if(!Confirm(this,"Remove round "+(n+1)+"?"))return;rounds.RemoveAt(n);Set("races",rounds);Render();
            });
            var add=Btn(body,"addRound","+ Add round",22,363,144,delegate{
                string id=Pick("courses","Choose circuit");
                if(id==null)return;rounds.Add(new Map{{"courses",new[]{id}},{"laps",1}});Set("races",rounds);Render();
                ((ListBox)body.Controls["rounds"]).SelectedIndex=rounds.Count-1;
            },true);
            add.Enabled=rounds.Count<(series?10:1);
            Func<int,string> line=i=>String.Format("{0:00}            {1,-5}      {2}",i+1,Val(rounds[i],"laps"),Lookup(Items(rounds[i],"courses")[0].ToString()));
            bool sync=false;
            for(int i=0;i<rounds.Count;i++)list.Items.Add(line(i));
            list.SelectedIndexChanged+=delegate{if(!sync&&list.SelectedIndex>=0){sync=true;roundSelection[E]=list.SelectedIndex;laps.Text=Val(rounds[list.SelectedIndex],"laps");sync=false;}};
            laps.TextChanged+=delegate{
                int i=list.SelectedIndex;if(sync||i<0)return;sync=true;rounds[i]["laps"]=Number(laps.Text);Set("races",rounds);list.Items[i]=line(i);sync=false;
            };
            replace.Enabled=remove.Enabled=laps.Enabled=rounds.Count!=0;
            int selected;
            if(rounds.Count>0)list.SelectedIndex=roundSelection.TryGetValue(E,out selected)?Math.Min(selected,rounds.Count-1):0;
            for(int k=0;k<2;k++){
                int offset=k==0?-1:1;
                Btn(body,k==0?"roundUp":"roundDown",k==0?"↑ Earlier":"↓ Later",179+k*114,363,103,delegate{
                    int from=list.SelectedIndex,to=from+offset;
                    if(from<0||to<0||to>=rounds.Count)return;
                    var item=rounds[from];rounds.RemoveAt(from);rounds.Insert(to,item);Set("races",rounds);Render();
                    ((ListBox)body.Controls["rounds"]).SelectedIndex=to;
                }).Enabled=rounds.Count>1;
            }
            if(series && rounds.Count<2)TextAt(body,rounds.Count==0?"Add Round 1 to preview the grid.":"Draft · Add Round 2 before page review.",410,362,348,38,9,Amber,true);
            var idBox=Box("identity","Stable event ID",Val(E,"id"),22,414,552,null,"A new ID starts independent progress. Existing saves keep old results.");
            idBox.ReadOnly=true;
            Btn(body,"newId","New ID",602,432,157,delegate{
                if(!Confirm(this,"Start new progress for this event and redirect local prerequisites? Used dependent events may need new IDs too."))return;
                string old=Val(E,"id"),fresh=Id();E["id"]=fresh;Redirect(old,fresh);Changed();Render();
            });
        }
        void Player(){
            Title("Player entry","Empty limits are unrestricted. These filters apply to your car independently of the rival grid.");
            string[] ranges={"power_hp","weight_kg","year"};string[] units={"Power (HP)","Weight (kg)","Model year"};
            for(int i=0;i<3;i++){
                int x=22+i*192;
                Num("entry."+ranges[i]+".min",units[i]+" min",x,82,99);
                Num("entry."+ranges[i]+".max","Max",x+106,82,70);
            }
            Num("entry.length_mm.max","Length max (mm)",597,82,163);
            Option("entry.car_kind","Car type","|road|race",22,146,149,"Road or race car as classified by retail.");
            Option("entry.drivetrain","Drivetrain","|FF|FR|MR|4WD",184,146,137,"Drive layout of the entered car.");
            Option("entry.aspiration","Aspiration","|na|turbo",335,146,154,"Engine induction.", "Any|Naturally aspirated|Turbo");
            Option("entry.tuning","Tuning","|none|racing_modification",502,146,258,"RM requires an eligible converted car.","Any|No tuning|Racing modification");
            string cap=Val(E,"entry.tires_max");
            Choice("playerTyres","Player tyres",new[]{"","max_normal","max_sports","normal","sports","hard","medium","soft","super_soft"},
                cap==""?Val(E,"retail.tires_exact"):"max_"+cap,22,210,238,v=>{
                    Set("entry.tires_max",v.StartsWith("max_")?v.Substring(4):null);
                    Set("retail.tires_exact",v!=""&&!v.StartsWith("max_")?v:null);
                },"Caps allow lower grades. Exact requires the chosen grade.",new[]{"Unrestricted","Up to Normal","Up to Sports","Exact Normal","Exact Sports","Racing Hard","Racing Medium","Racing Soft","Racing Super Soft"});
            Cars("entry.cars","Eligible cars   /   leave empty for all",275,210,485);
            ListField("entry.countries","Countries",22,274,233,"Comma-separated country codes from the game.");
            ListField("entry.tags","Required tags",270,274,234,"Comma-separated native event tags.");
            ListField("entry.not_tags","Excluded tags",518,274,242,"Comma-separated native event tags to exclude.");
            BodyFilter("retail.body",340);
        }
        void BodyFilter(string path,int y){
            Box(path+".style","Body style",Val(E,path+".style"),22,y,166,v=>Set(path+".style",v.Trim()==""?null:v.Trim()),"Use an estimated style from the car browser, e.g. Coupe. Clear exceptions before removing a style.");
            Cars(path+".add","Include exceptions",202,y,270);
            Cars(path+".remove","Exclude exceptions",486,y,274);
            TextAt(body,"Optional body filter. Styles are estimates. Review checks the final selection.",22,y+56,733,28,9,Slate);
        }

        void Rewards(){
            bool series=Val(E,"format")=="series";
            Title("Rewards & unlocks","Payouts apply to each race. Only the final standing decides championship rewards and unlocks.");
            var pays=Items(E,"pays").ToList();
            if(pays.Count!=6)throw new InvalidDataException("Retail needs six credit payouts.");
            for(int i=0;i<6;i++){
                int n=i;
                Box("pay"+n,"P"+(n+1)+"  /  Cr.",Convert.ToString(pays[n],CultureInfo.InvariantCulture),22+i*125,84,112,v=>{
                    pays[n]=Number(v);Set("pays",pays);
                },"Six payouts in descending order. Places past sixth earn no listed credits.");
            }
            bool credits=Val(E,"retail.credits_only")=="True";
            Choice("part","Part reward",new[]{"","credits","0","1","2","3","4","5"},credits?"credits":Val(E,"part_tier"),22,156,190,v=>{
                if(v=="credits"&&Get(E,"prize")!=null){
                    if(!Confirm(this,"Remove the prize car and award only credits?")){Render();return;}Set("prize",null);
                }
                Set("retail.credits_only",v=="credits"?(object)true:null);
                Set("part_tier",v=="credits"?null:Number(v));Render();
            },"The tier controls the native part reward pool. Credits only excludes prize cars and parts.",
                new[]{"Default (tier 0)","Credits only","Tier 0","Tier 1","Tier 2","Tier 3","Tier 4","Tier 5"});
            string prize=Items(E,"prize.cars").Select(x=>x.ToString()).FirstOrDefault();
            var field=Box("prize",series?"Title prize":"Race win prize",prize==null?"No prize car":Lookup(prize),227,156,325,null);
            field.ReadOnly=true;tips.SetToolTip(field,field.Text);
            Btn(body,"pickPrize","Choose car",565,175,111,delegate{
                string id=Pick("cars","Select a prize car",prize);
                if(id!=null){Set("prize",new Map{{"cars",new[]{id}},{"when",series?"series_win":"win"}});Render();}
            }).Enabled=!credits;
            Btn(body,"clearPrize","Clear",688,175,73,delegate{Set("prize",null);Render();}).Enabled=prize!=null;
            if(series){
                Num("title_bonus","Title bonus (Cr.)",22,228,190,"Winner’s bonus from 1 to 500,000 Cr.");
                ListField("points","Points per place   /   blank uses 8, 6, 4, 3, 2, 1",227,228,533,
                    "Comma-separated integers. Start positive, never rise. Unranked or outside the table earns zero.",true);
            }
            L("Unlock this event",22,307,735);
            var options=new List<string>{"Available immediately"};
            var refs=new List<string>{""};
            var gate=GateOf(E);
            string value=gate==""?"":(Get(E,"retail.requires_win")==null?"Finish ":"Win ")+gate;
            foreach(var other in book.events.Take(current)){
                foreach(string verb in new[]{"Finish ","Win "}){
                    options.Add(verb+Val(other,"name")+"   /   "+Val(other,"id"));refs.Add(verb+Val(other,"id"));
                }
            }
            Choice("gate","Earlier event on this page",refs.ToArray(),value,22,335,738,v=>{
                Set("retail.requires_win",v.StartsWith("Win ")?v.Substring(4):null);
                Set("retail.requires_finish",v.StartsWith("Finish ")?v.Substring(7):null);
            },"Finish accepts any recorded final place. Win needs first overall.",options.ToArray());
            TextAt(body,"Finish accepts any final place. Win requires first overall. A single round of a series does not count.",22,398,732,49,10,Slate);
        }
    }
}
