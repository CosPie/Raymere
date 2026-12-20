#version 300 es
precision highp float;
in vec2 uv;
layout(location=0) out vec4 surface;
layout(location=1) out vec4 backdrop;
uniform sampler2D photo;
uniform float night;
const vec2 px=vec2(1./2172.,1./724.);
vec3 readAt(vec2 shift){return texture(photo,uv+shift*px).rgb;}
float heightAt(vec3 c){
  // Negative relief in the ink and a raised channel for the red solar disc.
  return dot(c,vec3(.19,.68,.13))+.13*max(0.,c.r-c.g);
}
const vec2 design=vec2(864.,288.);
float box(vec2 p,vec2 mid,vec2 halfSize){
  vec2 d=abs(p-mid)-halfSize;
  return 1.-smoothstep(-1.,1.,max(d.x,d.y));
}
float tree(vec2 p,vec3 ink){
  float zone=smoothstep(708.,718.,p.x)*smoothstep(78.,82.,p.y)*smoothstep(0.,4.,max(p.x-752.,p.y-110.))*(1.-smoothstep(166.,179.,p.y));
  float darkness=1.-smoothstep(mix(.32,.064,night),mix(.57,.116,night),dot(ink,vec3(.23,.62,.15)));
  float trunk=smoothstep(837.,860.,p.x+.66*(p.y-133.))*smoothstep(120.,159.,p.y);
  return max(zone*darkness,trunk);
}
vec3 skyStrip(vec2 p,float center,float dy){
  vec2 a=vec2(p.x,center-dy),b=vec2(p.x,center+dy);
  vec3 top=vec3(0.),low=vec3(0.);
  for(int i=-3;i<=3;i++){
    vec2 off=vec2(float(i)*.96,0.);
    top+=texture(photo,(a+off)/design).rgb;
    low+=texture(photo,(b+off)/design).rgb;
  }
  float f=clamp(.5+(p.y-center)*.5/dy,0.,1.);
  float grit=fract(51.83*fract(dot(p,vec2(.067,.0058))))-.5;
  return mix(top,low,f)/7.+grit*.029;
}
void main(){
  vec3 c=readAt(vec2(0.));
  vec3 a=readAt(vec2(-1.6,0)),b=readAt(vec2(1.6,0));
  vec3 d=readAt(vec2(0,-1.6)),e=readAt(vec2(0,1.6));
  vec3 l=readAt(vec2(-4.4,0)),r=readAt(vec2(4.4,0));
  vec3 t=readAt(vec2(0,-4.4)),w=readAt(vec2(0,4.4));
  vec2 slope=vec2(heightAt(a)-heightAt(b),heightAt(d)-heightAt(e));
  vec2 volume=vec2(heightAt(l)-heightAt(r),heightAt(t)-heightAt(w));
  vec2 normal=.70*slope+.30*volume;
  // Chroma includes edges where the shadow and the paper have the same luma.
  vec3 ex=a-b,ey=d-e;
  float delta=sqrt(dot(ex,ex)+dot(ey,ey))*.58;
  float line=smoothstep(.023,.172,delta*(1.+night*.75));
  float crest=smoothstep(.009,.14,normal.y+abs(normal.x)*.43);
  float ridge=(line*.76+crest*.42)*smoothstep(.012,.095,length(volume)+.035);
  float value=heightAt(c);
  float water=smoothstep(.765,.80,uv.y)*(1.-smoothstep(.772,.87,uv.x))*smoothstep(.19,.43,uv.x);
  float pine=smoothstep(.73,.91,uv.x)*(1.-smoothstep(.24,.46,value+night*.12));
  float depth=.08+.42*smoothstep(.39,.83,uv.y)+.27*(1.-value)+pine*.28+water*.12;
  vec2 p=uv*design;
  vec3 base=c;
  // Two birds are replaced with articulated silhouettes at runtime.
  vec2 local=p+vec2(night*12.,0.);
  float birds=1.-smoothstep(.84,1.08,min(length((local-vec2(693.,69.))/vec2(13.,7.8)),length((local-vec2(714.,77.))/vec2(11.,6.8))));
  if(birds>0.){
    vec3 upper=vec3(0.),lower=vec3(0.);
    for(int i=-4;i<=4;i++){
      float u=p.x+float(i)*.94;
      upper+=texture(photo,vec2(u,60.+.37*float(i))/design).rgb;
      lower+=texture(photo,vec2(u,85.+.41*float(i))/design).rgb;
    }
    vec3 fill=mix(upper,lower,clamp((p.y-60.)/25.,0.,1.))/9.;
    float grit=fract(51.83*fract(dot(p,vec2(.067,.0058))))-.5;
    base=mix(c,fill+grit*.045,birds);
  }
  float strip=box(p,vec2(453.,91.),vec2(138.,8.3));
  float strip2=box(p,vec2(680.,126.),vec2(115.,6.6));
  float strip3=box(p,vec2(793.,48.),vec2(85.,6.));
  strip*=1.-smoothstep(519.,544.,p.x);
  strip2*=smoothstep(mix(675.,636.,night),mix(687.,650.,night),p.x)*(1.-smoothstep(719.,747.,p.x));
  if(strip>0.)base=mix(base,skyStrip(p,91.,8.5),strip);
  if(strip2>0.)base=mix(base,skyStrip(p,126.,7.),strip2);
  if(strip3>0.)base=mix(base,skyStrip(p,48.,6.5),strip3);
  float pineAlpha=tree(p,c)*(1.-birds);
  if(pineAlpha>.001){
    vec3 fill=vec3(0.);float total=0.;
    for(int i=0;i<12;i++){
      float angle=float(i)*2.4;
      vec2 q=p+vec2(cos(angle),sin(angle))*(3.+float(i)*1.1);
      vec3 sampleInk=texture(photo,q/design).rgb;
      float weight=(1.-smoothstep(.01,.3,tree(q,sampleInk)))/(1.+float(i));
      fill+=sampleInk*weight;total+=weight;
    }
    vec3 replacement=total>.02?fill/max(.001,total):texture(photo,vec2(705.,p.y)/design).rgb;
    base=mix(base,replacement,smoothstep(.03,.76,pineAlpha));
  }
  backdrop=vec4(base,pineAlpha);
  float mask=max(birds,max(strip,max(strip2,strip3)));
  normal*=1.-mask;ridge*=1.-mask;
  surface=vec4(.5+clamp(normal*1.8,vec2(-.49),vec2(.49)),min(1.,ridge),min(1.,depth));
}
