struct RockLeaf {
    @builtin(position) clip:vec4f,
    @location(0) normal:vec3f,
    @location(1) world:vec3f,
    @location(2) color:vec3f,
}

@vertex fn rock(@builtin(vertex_index) index:u32,@location(0) root:vec4f)->RockLeaf{
    let origin=scenery_root(root);
    let d=distance(origin,f.eye.xyz)/f.scenery_scale;
    let cell=scenery_grid(index,d);
    let seed=hash(root.xz*.19+vec2f(11.3,5.7));
    let cover=1.-smoothstep(240.,1600.,d);
    let scale=(.72+3.15*hash(root.zx*.41+17.))*growth(root.w,cover);
    let axis=vec3f(1.,.45+.52*seed,.59+.58*hash(root.xz*.53+91.));
    let angle=cell.x+seed*6.2831853;
    let t=cell.y*2.-1.;
    let spoke=vec3f(cos(angle),0.,sin(angle));
    let outline=1.+.12*cos(angle*3.+t+seed*37.)+.074*sin(angle*5.+t*6.);
    let radial=sqrt(max(0.,1.-t*t));
    let offset=spoke*radial*outline+vec3f(.21*t,t*(1.36-.36*t*t),.08*t);
    let point=origin+scale*(axis*offset-vec3f(0.,.16,0.));
    let normal=normalize((spoke*radial+vec3f(0.,t,0.))/axis);
    let shade=mix(vec3f(.133,.119,.092),vec3f(.088,.099,.104),seed)*(.56+.58*smoothstep(-.3,.64,t));
    return RockLeaf(f.vp*vec4f(point,1.),normal,point,shade);
}

@fragment fn rocks(v:RockLeaf)->ScenePixel{
    let dx=dpdx(v.world);
    let dy=dpdy(v.world);
    let dist=distance(v.world,f.eye.xyz);
    let view=normalize(f.eye.xyz-v.world);
    let face=normalize(cross(dy,dx));
    var normal=normalize(v.normal+.53*face*sign(dot(face,v.normal)));
    let detail=1.-smoothstep(180.,640.,dist/f.scenery_scale);
    var color=v.color;
    var rough=.81;
    if(detail>0.){
        let tilt=vec2f(.55,-.86);
        let stone=ground((v.world.xz+tilt*v.world.y)/8.5,0,
            (dx.xz+tilt*dx.y)/8.5,(dy.xz+tilt*dy.y)/8.5);
        let grain=clamp(dot(stone.base,vec3f(3.2)),.46,1.83);
        let moss=smoothstep(.55,.78,noise(v.world.xz*.74))*saturate(normal.y);
        color*=mix(vec3f(1.),mix(vec3f(grain),vec3f(.62,.91,.37),moss)*stone.arm.r,detail);
        normal=normalize(normal+detail*.53*vec3f(stone.normal.x,0.,-stone.normal.y));
        rough=mix(rough,stone.arm.g,detail);
    }
    let wet=max(1.-smoothstep(1.,6.,v.world.y),.7*wetness(v.world.xz));
    color*=1.-.47*wet;
    let beam=direct_light(v.world)*aircraft_shadow(v.world+.03*normal);
    let fill=vec3f(.29,.4,.56)*(.57+.43*normal.y)*skylight(v.world.y);
    let rgb=color*(fill+headlight(v.world,normal))+beam*sunlight_brdf(color,normal,view,max(.24,rough-.35*wet),0.,saturate(dot(normal,f.key.xyz)));
    return ScenePixel(vec4f(composite(rgb,v.clip.xy/vec2f(f.right.w,f.up.w),dist),0.),1./v.clip.w);
}
