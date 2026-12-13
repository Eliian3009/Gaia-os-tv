#version 300 es
precision highp float;
const vec2 P[6]=vec2[6](vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
out vec2 v_uv;
void main(){ vec2 p=P[gl_VertexID]; v_uv=vec2(p.x*0.5+0.5, 0.5-p.y*0.5); gl_Position=vec4(p,0.0,1.0); }
