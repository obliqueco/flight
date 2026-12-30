if(f.scene.wheels.w < 0.){
    let ray=normalize(v.direction);
    let origin=f.eye.xyz-f.model[3].xyz;
    let bounds=vec3f(64.,48.,64.);
    let reach=(bounds-sign(ray)*origin)/max(abs(ray),vec3f(.00001));
    let t=min(reach.x,min(reach.y,reach.z));
    let p=origin+t*ray;
    let wall=select(p.xy,p.zy,reach.x<reach.z);
    let uv=select(wall,p.xz,reach.y==t)/2.;
    let edge=abs(fract(uv+.5)-.5);
    let width=max(fwidth(uv),vec2f(.001));
    let line=1.-smoothstep(.0,1.1,min(edge.x/width.x,edge.y/width.y));
    let shade=.29+.09*ray.y-.08*smoothstep(38.,94.,t);
    let grey=shade*(1.-.23*line);
    return ScenePixel(vec4f(grey*.95,grey,grey*1.06,0.),t/length(v.direction));
}
