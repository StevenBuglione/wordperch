// Run inside Pencil's execute tool on docs/tv-redesign/pen/Wordperch-TV-v2.pen.
// Writes the kit's token variables next to the .pen file; move the result to design/kit/pencil-variables.json,
// then run: python3 design/pencil/scripts/tokens.py
const v=GetVariables();const out={themes:v.themes,variables:{}};
for(const[k,d]of Object.entries(v.variables))if(/^(color|font|type|control|nav|radius|well|space|focus|motion)\./.test(k))out.variables[k]=d;
WriteAsset("kit-export/pencil-variables.json",JSON.stringify(out,null,1));
