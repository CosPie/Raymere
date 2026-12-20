#version 300 es
precision highp float;
in vec2 uv;
out vec4 result;
uniform sampler2D photo;
uniform sampler2D relief;
uniform vec2 pointer;
uniform vec2 crop;
uniform vec2 canvasSize;
uniform vec4 material; // grain, reflected light, falloff, emboss
uniform vec2 finish;   // iridescence, perspective
uniform float night, amount, lettering;


float h(vec2 p){
  vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
  q+=dot(q,q.yzx+33.33);
  return fract((q.x+q.y)*q.z);
}
float noise(vec2 p){
  vec2 i=floor(p), f=fract(p);
  f=f*f*(3.-2.*f);
  return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+1.),f.x),f.y);
}
float bell(float x){return exp2(-x*x);}
vec3 spectrum(float f) {
  return .55+.45*cos(6.2831853*(f+vec3(.0,.344,.672)));
}
// Each fixed facet tilts differently. The glints move only as the light moves.
vec2 facet(vec2 p,vec2 tilt,float density){
  vec2 cell=floor(p);
  vec2 local=fract(p)-.5;
  float seed=h(cell);
  vec2 facetNormal=vec2(h(cell+7.7),h(cell+5.9))*2.-1.;
  float cut=dot(abs(local+.17*facetNormal),vec2(.8,1.2));
  float speck=1.-smoothstep(.07,.46,cut);
  float shine=bell(dot(facetNormal,normalize(vec2(.81,.47)))*4.1+dot(tilt,vec2(4.4,2.6)));
  return vec2(speck*(.23+shine*1.9),speck*shine)*smoothstep(.995-.76*density,1.-.58*density,seed);
}
uniform sampler2D ground;
uniform vec2 cloudFx,mistFx,waterFx,pineFx,rayFx;
uniform vec3 drops[6];
uniform vec3 wind; // impulse xy, passing gust
uniform vec4 echo;
uniform float flash,waveStrength;
uniform vec2 angleOffset;
const vec2 design=vec2(864.,288.);
float sat(float x){return clamp(x,0.,1.);}
float windowMask(vec2 p,vec2 c,vec2 r){
  vec2 q=abs(p-c)-r;
  return 1.-smoothstep(-1.,1.,max(q.x,q.y));
}
vec3 landscape(inout vec2 pos,out vec4 sheet,out float water,out vec3 radiance){
  vec2 orig=pos*design;
  float z=smoothstep(138.,233.,orig.y);
  float lake=smoothstep(223.4,227.,orig.y)*smoothstep(180.,305.,orig.x);
  float shore=1.-smoothstep(679.,699.,orig.x+max(orig.y-243.,0.)*2.1);
  water=lake*shore;
  vec2 farOffset=angleOffset*(.58+z*1.9+.44*water);
  vec2 p=orig+farOffset;
  vec2 branch=orig+angleOffset*4.9;
  float clock=pineFx.y;
  float flex=(1.-smoothstep(726.,855.,branch.x))+.48*windowMask(branch,vec2(798,101),vec2(29,19));
  float breeze=sin(clock*1.36+p.x*.051)*.64+.24*sin(clock*2.64+p.y*.076)+.12*sin(clock*4.+p.x*.22);
  float gust=wind.z*bell((p.x-777.)*.008);
  float bend=flex*pineFx.x*(breeze+gust*1.85+wind.x*1.4);
  branch-=vec2(bend*.8,bend*1.3+flex*wind.y*pineFx.x);
  vec2 pineUV=branch/design;
  float alpha=texture(ground,pineUV).a;
  float glitter=0.,crest=0.,reflection=0.;
  if(water>.0){
    float t=waterFx.y;
    float depth=sat((p.y-224.)/64.);
    vec2 sea=vec2(p.x*.060,(p.y-224.)*1.47/(1.+depth*.35));
    float a=noise(sea+vec2(t*.84,-t*.57));
    float b=noise(sea*vec2(.46,.68)-vec2(t*.47,-t*.62));
    float c=sin(p.y*1.26+t*1.75+b*6.+a*3.+p.x*.02);
    float d=(a-.5)*1.73+(b-.5)*1.25+c*.31;
    float pull=0.;
    for(int i=0;i<6;i++){
      float age=drops[i].z;
      if(age<0.||age>2.45)continue;
      vec2 dp=(p-drops[i].xy)*vec2(1.,4.55);
      float radius=length(dp);
      float wave=radius-44.*age+(a-.5)*2.2+(b-.5)*2.6;
      float envelope=bell(wave*.053)*smoothstep(0.,.11,age)*(1.-smoothstep(.2,2.45,age));
      pull+=waveStrength*sin(wave*.39)*envelope;
      float glint=max(0.,cos(wave*.42));
      crest+=waveStrength*glint*glint*envelope*(.16+.63*abs(dp.y)/(radius+1.)+.33*b)*(.29+.77*a);
    }
    float w=waterFx.x*(.48+depth)*water;
    p+=vec2(d*1.35,d*.95)*w+vec2(2.9,1.84)*pull*water;
    reflection=bell((p.x-610.)/(16.+depth*47.));
    glitter=(smoothstep(.56,.94,a*.52+b*.48+c*.18)*(.092+reflection*.63)+
             smoothstep(.8,.97,a)*.14)*w;
  }
  pos=p/design;
  vec4 bg=texture(ground,pos);
  vec3 ink=bg.rgb;
  sheet=texture(relief,pos);
  if(bg.a>.0)sheet=mix(sheet,vec4(.5,.5,0.,0.),bg.a);
  float t=cloudFx.y;
  vec2 cp=p;
  float flow=sin(.060*t)*32.+sin(.024*t)*18.;
  cp.x-=cloudFx.x*(flow+(.84+sin(t*.096))*(p.y-100.)*.11)+angleOffset.x*.6;
  cp.y-=cloudFx.x*(sin(.18*t+cp.x*.009)*1.12+.4*sin(.11*t));
  float strip=max(windowMask(cp,vec2(453.,91.),vec2(138.,8.3)),
    max(windowMask(cp,vec2(680.,126.),vec2(115.,6.6)),windowMask(cp,vec2(793.,48.),vec2(85.,6.))));
  vec2 center=mix(vec2(610.,122.5),vec2(611.,111.5),night);
  float distanceToSun=length(p-center);
  float skyMask=1.-smoothstep(142.,177.,p.y);
  float shadow=sin(t*.137+.35)*.5+.5;
  vec3 mistColor=mix(vec3(1.,.867,.684),vec3(.53,.752,.93),night);
  vec3 sunTint=mix(vec3(1.,.847,.5),vec3(1.,.847,.616),night);
  if(cloudFx.x>0.&&strip>.001){
    vec3 src=texture(photo,cp/design).rgb;
    vec3 base=texture(ground,cp/design).rgb;
    float cloud=smoothstep(.031,.56,dot(src-base,vec3(.51,1.36,.38)))*mix(1.48,.35,night)*strip;
    cloud*=(1.-texture(ground,cp/design).a)*(1.-smoothstep(721.,748.,cp.x)*step(90.,cp.y));
    ink=mix(ink,mix(vec3(1.,.978,.824),vec3(.87,.853,.822),night),min(.9,cloud*(1.+cloudFx.x*.24)));
    sheet.b=max(sheet.b,cloud*.57);
  }
  if(cloudFx.x>0.&&skyMask>.0){
    vec2 q=p*vec2(.006,.057)-vec2(.076*t,.085*sin(t*.17));
    float vapor=noise(q)*.66+noise(q*2.35)*.34;
    float veil=smoothstep(.47,.92,vapor)*skyMask*cloudFx.x*smoothstep(70.,350.,p.x);
    ink=mix(ink,mistColor,veil*mix(.22,.077,night));
    shadow*=1.-veil;
  }
  if(mistFx.x>0.&&p.y>116.&&p.y<238.){
    float t=mistFx.y;
    vec2 q=vec2(p.x*.012-t*.088,p.y*.085+.33*sin(t*.19+p.x*.02));
    float eddy=noise(q)*.54+noise(q*2.02+vec2(t*.078,0.))*.31+noise(q*4.1)*.15;
    float bank=bell((p.y-173.+sin(p.x*.017+t*.21)*8.)*.087)+
               bell((p.y-207.+sin(p.x*.022-t*.18)*6.)*.116)*.87;
    float fog=bank*smoothstep(.29,.79,eddy)*mistFx.x*smoothstep(180.,340.,p.x);
    ink=mix(ink,mistColor,fog*mix(.36,.204,night));
  }
  float rays=0.;
  if(rayFx.x>0.){
    vec2 dir=p-center;
    float beam=dir.x/max(26.,dir.y+62.)+.062*sin(rayFx.y*.37);
    float shaft=bell((beam+1.28)*7.)*.54+bell((beam+1.05)*9.)+bell((beam+.81)*18.)*.74+
       bell((beam+.66)*4.)*.52+bell((beam-.50)*12.)*.39;
    rays=(shaft*(1.-night)*smoothstep(4.,54.,dir.y)*bell(dir.y*.009)*(.12+flash*.35)
      +bell(distanceToSun*mix(.010,.021,night))*(.10+.033*sin(rayFx.y*.58)+flash*.12))*(.6+.4*shadow)*rayFx.x;
  }
  ink+=sunTint*rays*(1.-ink*.9);
  ink=mix(ink,texture(photo,pineUV).rgb,alpha);
  pos=mix(pos,pineUV,alpha);
  sheet=mix(sheet,texture(relief,pineUV),alpha);
  vec3 tint=mix(mix(vec3(1.,.84,.47),vec3(.56,.80,1.),night),sunTint,reflection);
  radiance=tint*(glitter+min(.43,crest*.44)*water)*(1.-alpha);
  return ink;
}

void main(){
  vec2 st=vec2(uv.x,1.-uv.y);
  vec2 centered=st-.5;
  vec2 pos=st*crop+(1.-crop)*vec2(.5,.57);
  vec2 lean=(pointer-.5)*vec2(2.,1.48);
  float cover=1.-lettering*(1.-smoothstep(.16,.42,st.x))*.68;
  float motion=amount*finish.y;
  pos+=motion*centered*crop*(dot(centered,lean)*.006-.009);
  vec4 sheet;float water;vec3 radiance;
  vec3 ink=landscape(pos,sheet,water,radiance);
  if(amount<.00001&&echo.z<.00001){
    result=vec4(ink+radiance,1.);
    return;
  }
  vec2 p=pos*vec2(2172.,724.);
  vec2 slope=(sheet.rg-.5)*2.;
  vec2 delta=(st-pointer)*vec2(canvasSize.x/canvasSize.y,1.);
  float radius=material.z;
  float dist=length(delta);
  float spot=bell(dist/radius*1.27);
  float aura=bell(dist/radius*.78);

  float mountain=smoothstep(.404,.643,pos.y)*(1.-water);
  float sunD=length(p-mix(vec2(1533.,308.),vec2(1536.,280.),night));
  float sunR=mix(149.,48.,night);
  float disc=1.-smoothstep(sunR-2.,sunR+2.,sunD);
  float ring=bell((sunD-sunR)*.41);
  float path=water*bell((pos.x-.707)*14.);
  float ripple=noise(p*vec2(.035,.75));
  vec2 v=p*mix(vec2(1.),vec2(.31,1.28),water);
  float silk=noise(v*.018);
  float chips=noise(v*.23);
  float broken=noise(v*.071);
  float fine=h(floor(v*.78));
  float grit=noise(v*.49);
  float density=material.x;
  vec2 light=lean+delta*vec2(.38,.42);
  vec2 fl=facet(v*.27+vec2(silk,broken)*1.25,light,density);
  vec2 small=facet(v*.51,light.yx*-1.,density);
  // Directional band reflected by the clear varnish.
  float plane=delta.x+.34*delta.y+lean.x*.25+lean.y*.19;
  float weave=.13*(silk-.5)+.041*(broken-.5);
  float band=bell((plane+weave)*2.7);
  float ribbon=bell((plane+.22+weave)*11.);
  float farBand=bell((plane-.68)*5.5);
  float sweep=band*.78+ribbon*.28+farBand*.32;
  float facing=dot(slope,normalize(vec2(-.32,.86)+lean*.43));
  float rough=mix(.27,.54,grit)+.12*broken;
  vec3 n=normalize(vec3(slope*material.w*1.65+(vec2(chips,grit)-.5)*.57*material.w,1.));
  vec3 halfV=normalize(vec3(-delta*.88+lean*.43+vec2(-.12,.18),1.));
  float pearl=pow(max(0.,dot(n,halfV)),mix(48.,9.,rough));
  float spec=pow(max(0.,dot(n,halfV)),mix(135.,42.,rough));
  float paper=(.13+.54*mountain+.77*water)*(1.-.54*disc);
  float grainField=mix(.26,1.,smoothstep(.23,.71,silk*.64+broken*.36));
  float reliefZone=clamp(.095+.66*mountain+.76*water+.64*sheet.b,0.,1.)*(1.-.65*disc);
  float edge=clamp(sheet.b*(.62+.62*max(0.,facing))+.7*ring,0.,1.);
  float plate=smoothstep(.74-.27*density,.93-.30*density,broken*.43+grit*.25+chips*.32);
  float goldDust=(fl.x+.36*small.x)*paper*grainField;
  float fracture=abs(fract((silk+.21*broken+.06*grit)*3.95)-.5);
  float vein=(1.-smoothstep(.0,.082,fracture))*plate;
  float fold=bell((.54*silk+.46*broken-.5)*15.);
  float inlay=(plate*(.65)+vein*.38+fold*(.21))*density;
  float metal=clamp(edge*(.82+.44*chips)+inlay*reliefZone*grainField*mix(1.,.59,night),0.,1.);
  // The moon and its trail retain a warm core against cool silver.
  float warmth=max(disc,max(ring,path));
  vec3 gilt=mix(vec3(1.,.55,.085),vec3(1.,.878,.47),clamp(chips*.8+pearl*.48,0.,1.));
  vec3 silver=mix(vec3(.355,.706,1.),vec3(.856,.965,1.),chips);
  vec3 tint=mix(gilt,silver,night*(1.-warmth));
  float phase=dot(lean,vec2(.37,-.27))+plane*.44+pos.y*.43+silk*.10+facing*.089;
  vec3 colorwave=spectrum(phase);
  float irid=finish.x*.52;
  tint=mix(tint,.29+.84*colorwave,irid*(1.-.61*warmth));
  float lit=spot*.86+aura*.14;
  float glancing=.25*sweep+.75*lit;
  float embossed=material.w*(.14*facing+.068*(chips-.5)*paper);
  float sparkle=goldDust*(.87*lit+.42*sweep)*(mix(1.13,.89,night));
  float foil=metal*(.74*lit+.41*sweep)*(.55+.62*grit+.42*spec)*mix(1.08,.82,night);
  foil+=water*(.06+.57*edge)*smoothstep(.54,.91,ripple)*(.8*band+lit)*1.15;
  float micro=(fine-.5)*(.024+.08*density)*glancing;
  vec3 coat=mix(vec3(1.,.835,.59),vec3(.50,.77,1.),night*(1.-warmth));
  coat=mix(coat,.33+.85*colorwave,irid);
  float varnish=(.128*lit+.091*sweep+.19*pearl*aura+.067*spec+.065*ribbon);

  varnish*=.63;
  vec3 diffuse=ink*(1.+glancing*embossed+micro);
  float strength=amount*cover*material.y;
  vec3 col=mix(ink,diffuse,min(1.,strength));
  col+=coat*varnish*strength*(1.-.76*ink)*mix(.95,.58,night);
  vec3 peak=mix(tint,vec3(1.,.99,.904),clamp(fl.y+spec*.43+.23*path,0.,.92));
  col=mix(col,tint,clamp(foil*strength*(.99),0.,.94));
  col+=peak*(.40*foil+sparkle)*strength*(1.-.66*col);
  float wake=bell(length((st-echo.xy)*vec2(canvasSize.x/canvasSize.y,1.))*2.68);
  col+=radiance+tint*wake*echo.z*edge*.48*(1.-col*.68);
  result=vec4(clamp(col,0.,1.),1.);
}
