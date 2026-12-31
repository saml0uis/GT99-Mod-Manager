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

        const string Ai="retail.ai";
        void Rivals(){
            bool fit=Get(E,Ai)!=null;
            Title("Rivals","AI level selects the driver profile. Pace uses reference seconds at Special Stage Route 5 and Laguna Seca.");
            Choice("mode","Grid selection",new[]{"native","fit"},fit?"fit":"native",22,83,235,v=>{
                if(v=="native"&&!Confirm(this,"Remove fitted limits and pins? GT99 will choose the opponents.")){Render();return;}
                Set(Ai,v=="native"?null:new Map{
                    {"class","base"},{"ps",new Map{{"min",100},{"target",200},{"max",300}}},{"tires_exact","hard"}
                });Render();
            },"Fitted grids use verified build measurements. They do not change player entry limits.",new[]{"GT99 selection","Fitted override"});
            Option("opponents.level","Driver level","b|a|ic|ib|ia|s",274,83,152,"B to S. Separate from the player's licence and the prize part tier.","B|A|IC|IB|IA|S");
            var pace=Items(E,"opponents.pace_s").ToList();while(pace.Count<2)pace.Add(null);
            for(int j=0;j<2;j++){
                int k=j;Box("pace"+j,k==0?"Fast end (s)":"Slow end (s)",Convert.ToString(pace[k],CultureInfo.InvariantCulture),445+j*164,83,149,v=>{
                    decimal n;pace[k]=Decimal.TryParse(v,NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out n)?(object)n:v;
                    Set("opponents.pace_s",pace);
                },"1 to 999 seconds, fast end first. Lower seconds suggest faster native cars. These are not targets for your circuit.");
            }
            if(!fit){
                TextAt(body,"GT99 builds the field",22,177,725,40,15,Ink,true);
                TextAt(body,"The game uses pace and difficulty to select rivals. Your player entry rules stay separate.\n\nChoose Fitted override to set PS or kg limits, choose car classes, mix games and pin rivals.",22,220,692,103,11,Slate);
                return;
            }
            Option(Ai+".class","Opponent class","base|road|factory|rally|race|rm|rm_base",22,149,236,
                "Race includes factory racers and conversions. RM uses actual conversion bodies. RM base stays unconverted.",
                "Any unconverted|Road|Factory racer|Rally|Race including RM|Racing modification|Unconverted RM base","base");
            var exact=Val(E,Ai+".tires_exact");var sports=Val(E,Ai+".tires_max")=="sports";
            Choice("aiTyres","Rival tyres",new[]{"","normal","sports","hard","medium","soft","super_soft","sports_filter"},sports?"sports_filter":exact,274,149,229,v=>{
                Set(Ai+".tires_max",v=="sports_filter"?"sports":null);
                Set(Ai+".tires_exact",v=="sports_filter"||v==""?null:v);
            },"An exact compound needs supporting measurements. The Sports filter keeps measured sports kits only.",
                new[]{"As measured","Normal","Sports","Racing Hard","Racing Medium","Racing Soft","Racing Super Soft","Measured Sports only"});
            var dup=Place(body,new CheckBox{Name="duplicates",Text="Allow repeat models",Checked=Val(E,Ai+".allow_duplicates")=="True"},524,169,235,32);
            dup.CheckedChanged+=delegate{Set(Ai+".allow_duplicates",dup.Checked);};
            tips.SetToolTip(dup,"Permit the same base car more than once. The solver varies paint where verified.");
            L("Active limits",22,217,130);L("Minimum",162,217,113);L("Target",290,217,113);L("Maximum",418,217,113);
            for(int i=0;i<2;i++){
                string field=Ai+(i==0?".ps":".kg");bool on=Get(E,field)!=null;
                var tick=Place(body,new CheckBox{Name=i==0?"ps":"kg",Text=i==0?"Power (PS)":"Weight (kg)",Checked=on},22,240+i*43,137,31);
                bool power=i==0;
                tick.CheckedChanged+=delegate{
                    int target=power?200:1100,offset=power?100:400;
                    Set(field,tick.Checked?new Map{{"min",target-offset},{"target",target},{"max",target+offset}}:null);Render();
                };
                tips.SetToolTip(tick,"An unchecked dimension imposes no limit and carries no scoring weight. Select at least one.");
                int j=0;
                foreach(var part in new[]{"min","target","max"}){
                    string path=field+"."+part;
                    var t=Place(body,new TextBox{Name=path,Text=Val(E,path),AccessibleName=tick.Text+" "+part,Enabled=on},162+j*128,244+i*43,111,27);
                    t.TextChanged+=delegate{Set(path,Number(t.Text));};
                    tips.SetToolTip(t,"Minimum and maximum are hard bounds. Target ranks eligible measured builds.");j++;
                }
            }
            Num(Ai+".seed","Tie-break seed",553,217,205,"A whole number breaks ties between equally close measured builds.");
            TextAt(body,"Use one or both limits.",553,276,213,34,9,Teal,true);
            L("Source games   /   none checked uses all installed",22,322,505);
            var games=Items(E,Ai+".games").Select(o=>o.ToString()).ToList();
            for(int i=1;i<=4;i++){
                string g="gt"+i;bool yes=catalog.rows.Any(r=>r.kind=="cars"&&r.id.StartsWith(g+"-"));
                var t=Place(body,new CheckBox{Name=g,Text=g.ToUpperInvariant(),Checked=games.Contains(g),Enabled=yes||games.Contains(g)},22+87*(i-1),349,80,27);
                t.CheckedChanged+=delegate{if(t.Checked)games.Add(g);else games.Remove(g);Set(Ai+".games",games.Count==0?null:games);};
            }
            Cars(Ai+".cars","Limit to these models",391,322,369);
            BodyFilter(Ai+".body",387);
        }
        void Pins(){
            if(Get(E,Ai)==null){
                Title("Rival pins","GT99 is choosing your rivals. Switch to Fitted override to choose specific opponents.");
                Btn(body,"toRivals","Edit rivals",22,107,134,delegate{tab=2;Render();},true);return;
            }
            Title("Rival pins","Preview the fitted field from Round 1. All rounds share these rivals. Only pinned choices are fixed.");
            var pins=Rows(E,Ai+".pins");
            int count=Int32.Parse(Val(E,"opponents.grid","6"))-1;
            var list=Place(body,new ListBox{Name="slots",AccessibleName="Rival slots",IntegralHeight=false,HorizontalScrollbar=true},22,88,739,223);
            var desc=TextAt(body,"",22,320,723,30,10,Teal,true);
            FitChoice[] field=checkedPage==null?null:checkedPage.breakdown[current].choices;
            bool changing=false;
            var kit=Box("kit","Optional kit ID from Review","",22,360,460,null,"An exact kit must match this car and pass every filter.");
            Func<int,Map> at=n=>pins.FirstOrDefault(v=>Val(v,"slot")==n.ToString());
            Action<int> reload=n=>{
                changing=true;list.Items.Clear();
                int max=pins.Select(r=>Math.Min(16,Convert.ToInt32(r["slot"]))).Concat(new[]{count}).Max();
                for(int i=1;i<=max;i++){
                    var p=at(i);
                    var fit=field!=null && i<=field.Length?field[i-1]:null;
                    string text=fit!=null?(fit.pinned?"Pinned":"Fitted")+"   ·   "+fit.ps+" PS   "+fit.kg+" kg   ·   "+FitName(fit)+(fit.body==fit.car?"":" (RM)")+"   ·   "+fit.car
                        :p==null?"Unpinned   ·   Preview grid to see the fitted car":"Pinned   ·   "+Lookup(Val(p,"car"))+"    "+Val(p,"kit");
                    list.Items.Add(i.ToString("00")+"      "+(i>count?"Outside grid   /   ":"")+text);
                }
                changing=false;list.SelectedIndex=Math.Min(n,max-1);
            };
            list.SelectedIndexChanged+=delegate{
                if(changing||list.SelectedIndex<0)return;
                var p=at(list.SelectedIndex+1);changing=true;kit.Enabled=p!=null;kit.Text=p==null?"":Val(p,"kit");
                int n=list.SelectedIndex;
                desc.Text=field!=null && n<field.Length?field[n].tyre+"   ·   "+field[n].kit
                    :p==null?"Unpinned. Fitted limits still apply.":Lookup(Val(p,"car"));changing=false;
            };
            kit.TextChanged+=delegate{
                if(changing)return;var p=at(list.SelectedIndex+1);if(p==null)return;
                Set(p,"kit",kit.Text.Trim()==""?null:kit.Text.Trim());Set(Ai+".pins",pins);
                if(field!=null){field=null;reload(list.SelectedIndex);}
            };
            Btn(body,"pin","Choose car",497,377,135,delegate{
                int i=list.SelectedIndex;var p=at(i+1);
                if(i>=count){UpdateStatus("Clear this out-of-range pin or increase the grid size.",true);return;}
                string id=Pick("cars","Choose a rival",p==null?"":Val(p,"car"));if(id==null)return;
                if(p!=null)pins.Remove(p);pins.Add(new Map{{"slot",i+1},{"car",id}});
                Set(Ai+".pins",pins);field=null;reload(i);
            },true);
            Btn(body,"unpin","Clear pin",642,377,119,delegate{
                int i=list.SelectedIndex;var p=at(i+1);if(p==null)return;pins.Remove(p);Set(Ai+".pins",pins.Count>0?pins:null);field=null;reload(i);
            });
            Btn(body,"previewGrid","Preview grid",22,432,155,async delegate{
                if(working)return;
                var first=Rows(E,"races").FirstOrDefault();
                if(first==null){UpdateStatus("Choose Race → Add round to set the first circuit.",true);return;}
                var input=Json().Serialize(new {id=Val(E,"id"),grid=count+1,track=Items(first,"courses")[0],ai=Get(E,Ai)});
                Wait(true,"Finding fitted rivals for this event…");
                try{
                    field=(await Task.Run(()=>Request("grid",null,input))).choices;
                    UpdateStatus("Fitted grid preview only. Review page checks every event and round.");
                }catch(Exception e){field=null;UpdateStatus(e.Message,true);}
                finally{Wait(false,null);reload(list.SelectedIndex);}
            },true);
            TextAt(body,"Preview uses the fitted limits and pins. Review page checks all rounds.",192,425,565,47,9.5f,Slate);
            reload(0);
        }
    }
}
