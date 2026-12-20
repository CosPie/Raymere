#version 300 es
precision highp float;
in vec4 hue;
in vec2 d;
out vec4 frag;
void main(){
  float f=max(0.,1.-dot(d,d));
  frag=vec4(hue.rgb,hue.a*f*f);
}
