// Run inside Pencil's execute tool. Lints every wp-component on the WordPerch Kit page (id PyxtN) and writes kit-export/components.json.
const P=["fill","stroke","cornerRadius","fontSize","fontFamily","fontWeight","lineHeight","gap","padding","height","width","icon","content","enabled","layout","alignItems","justifyContent","theme","variant","ref"];
const out={kit:"1.0.0",file:"docs/tv-redesign/pen/Wordperch-TV-v2.pen",page:"WordPerch Kit",components:[]};const errs=[],warns=[];
const raw=x=>typeof x==="string"&&x[0]==="#"&&!(x.length===9&&x.endsWith("00"));
Get("PyxtN",(n,c)=>{if(n.type!=="variants"||!n.metadata||n.metadata.type!=="wp-component")return;c.skipChildren();const allow=({Cover:"Cover Title",Avatar:"Avatar Initials"})[n.name]||"";
 const comp={name:n.name,id:n.id,compose:n.metadata.compose,axes:n.reusable,metadata:n.metadata,variants:[]};
 for(const v of Get(n.id,{depth:1}).children){const layers=[];const names={};
  Get(v.id,(m,cc)=>{const o={name:m.name,type:m.type,depth:cc.depth};for(const p of P)if(m[p]!==undefined)o[p]=m[p];layers.push(o);
   if(cc.depth>0)names[m.name]=(names[m.name]||0)+1;
   if(m.type!=="ref"){if(raw(m.fill))errs.push(n.name+" / "+v.name+" / "+m.name+": raw fill "+m.fill);if(raw(m.stroke))errs.push(n.name+" / "+v.name+" / "+m.name+": raw stroke "+m.stroke)}
   if(m.type==="text"){if(!(typeof m.fontFamily==="string"&&m.fontFamily[0]==="$"))errs.push(n.name+" / "+m.name+": raw font");if(typeof m.fontSize==="number"&&!allow.includes(m.name))warns.push(n.name+" / "+v.name+" / "+m.name+": font size "+m.fontSize)}
   if(m.type==="ref")cc.skipChildren()});
  for(const[k,x]of Object.entries(names))if(x>1&&!/^(Popover Item|Item Label|Sheet Row|Option Label|Nav Label|Tab Icon|Tab Label|Skeleton Line)/.test(k))errs.push(n.name+" / "+v.name+": duplicate layer "+k);
  comp.variants.push({id:v.id,name:v.name,variant:v.reusable,layers})}
 out.components.push(comp)});
WriteAsset("kit-export/components.json",JSON.stringify(out,null,1));
Print("components",out.components.length,"variants",out.components.reduce((a,c)=>a+c.variants.length,0),"errors",errs.length,"warnings",warns.length);Print(errs.concat(warns).join(" | "))
