@group(0) @binding(38) var crowns:texture_2d_array<f32>;

struct Leaf {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) world:vec3f,
    @location(2) tint:vec3f,
    @location(3) @interpolate(flat) layer:i32,
    @location(4) @interpolate(flat) lighting:vec3f,
}

fn scenery_root(root:vec4f)->vec3f{
    let shift=round((f.eye.xz-root.xz)/period)*period;
    var point=root.xyz+vec3f(shift.x,0.,shift.y);
    point.y-=subsidence(point.xz);
    if(point.y<1.){point.y=-100.;}
    return point;
}

fn scenery_grid(index:u32,d:f32)->vec2f{
    var cell=vec2f(f32(index%8u),f32(index/8u));
    cell-=cell%vec2f(2.)*smoothstep(140.,240.,d);
    cell.y-=cell.y%4.*smoothstep(420.,700.,d);
    return cell*vec2f(.78539816,.125);
}

fn growth(rank:f32,coverage:f32)->f32{
    return smoothstep(0.,.13,(coverage-rank)/max(.0001,1.-rank));
}

@vertex fn tree(@builtin(vertex_index) index:u32,@location(0) root:vec4f)->Leaf{
    let origin=scenery_root(root);
    if(origin.y<12.){return Leaf();}
    let delta=f.eye.xyz-origin;
    let d=length(delta)/f.scenery_scale;
    let seed=hash(root.xz*.37);
    let humid=habitat_at(root.xz).r;
    let pine=seed<.25+.59*smoothstep(65.,420.,root.y)+.18*(1.-humid);
    let cover=1.-smoothstep(480.,2450.,d);
    let height=mix(7.2,15.8,hash(root.zx*.53))*growth(root.w,cover);
    let width=height*select(.88,.61,pine)*(.84+.27*hash(root.xz*.22));
    let uv=vec2f(f32(index%2u),f32((index/2u)%2u));
    let card=index/4u;
    let layer=select(0,4,pine)+(i32(hash(root.zx*.21)*4.)+i32(card))%4;
    let toward=normalize(delta+vec3f(.001,0.,.001));
    let right=normalize(vec3f(toward.z,0.,-toward.x));
    let up=vec3f(0.,1.,0.);
    let tilt=smoothstep(.45,.96,abs(toward.y));
    var along=right;
    var vertical=mix(up,cross(toward,right),tilt);
    var weight=1.;
    if(card!=0u){
        let angle=seed*1.3+f32(card)*1.5707963;
        along=vec3f(cos(angle),0.,sin(angle));
        vertical=up;
        weight=select(1.-smoothstep(420.,700.,d),1.-smoothstep(140.,240.,d),card==2u);
    }
    let wind=.014*uv.y*sin(f.eye.w*1.7+root.x*.13+root.z*.09);
    let center=origin+height*(up*.525+vec3f(wind,0.,wind*.47));
    let p=center+(uv.x-.5)*width*along+(uv.y-.57)*height*vertical;
    let deciduous=mix(vec3f(.101,.113,.036),vec3f(.046,.104,.031),humid);
    let tint=select(deciduous,vec3f(.029,.061,.029),pine)*(.72+.56*hash(root.xz*.71+3.));
    let light=direct_light(origin+up*height*.72);
    return Leaf(f.vp*vec4f(p,1.),uv,p,tint,layer,vec3f(light,weight,dot(along,f.key.xyz)));
}

struct LeafPixel {
    @location(0) radiance:vec4f,
    @location(1) depth:f32,
    @builtin(sample_mask) mask:u32,
}

@fragment fn foliage(v:Leaf)->LeafPixel{
    let sample=textureSampleBias(crowns,linear_repeat,v.uv,v.layer,-.33);
    let alpha=smoothstep(.08,.79,sample.a)*v.lighting.y;
    let count=u32(round(4.*alpha));
    if(count==0u){discard;}
    let bark=vec3f(.066,.038,.019);
    let texel=sample.rgb/max(.001,sample.a);
    let albedo=mix(bark,v.tint,texel.b)*texel.r*1.56;
    let view=v.world-f.eye.xyz;
    let dist=length(view);
    let toward_sun=dot(view/dist,f.key.xyz);
    let through=.32*pow(saturate(toward_sun),4.)*texel.b;
    let side=(v.uv.x-.5)*1.35+(texel.g-.5)*1.55;
    let sunny=saturate(.24+.38*v.uv.y+side*v.lighting.z-.27*toward_sun);
    let light=vec3f(.31,.43,.56)*(.58+.42*v.uv.y)*skylight(v.world.y)+vec3f(2.45,1.87,1.26)*f.light.rgb*v.lighting.x*(sunny+through)
        +headlight(v.world,normalize(f.eye.xyz-v.world));
    let rgb=composite(albedo*light,v.clip.xy/vec2f(f.right.w,f.up.w),dist);
    return LeafPixel(vec4f(rgb,0.),1./v.clip.w,(1u<<count)-1u);
}
