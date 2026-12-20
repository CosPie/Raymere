#version 300 es
layout(location=0) in vec2 xy;
layout(location=1) in vec4 tint;
layout(location=2) in vec2 radial;
uniform vec2 crop;
out vec4 hue;
out vec2 d;
void main(){
  vec2 st=(xy/vec2(864.,288.)-(1.-crop)*vec2(.5,.57))/crop;
  gl_Position=vec4(st*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
  hue=tint;d=radial;
}
