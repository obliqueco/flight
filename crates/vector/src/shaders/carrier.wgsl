struct Carrier {
    berths:array<vec4f,4>,
    shuttle_z:f32, nose_wheel:f32, hook:f32, wire_spacing:f32
}
@group(0) @binding(32) var<uniform> ship:Carrier;
@group(0) @binding(33) var carrier_depth:texture_depth_2d;
@group(0) @binding(34) var deck_maps:texture_2d_array<f32>;
@group(0) @binding(35) var hull_maps:texture_2d_array<f32>;
@group(0) @binding(36) var fitting_maps:texture_2d_array<f32>;
@group(0) @binding(42) var deck_paint:texture_2d<f32>;

fn landing_stripes(base:vec3f,p:vec2f,span:f32)->vec3f{
    let slope=.15104;
    let cross_deck=p.y+slope*p.x;
    let port=cross_deck<1247.;
    let side=select(-1.,1.,port);
    let y=(cross_deck-select(1524.75,969.75,port))*side;
    let x=p.x-side*y*slope/(1.+slope*slope);
    if(y< -62. || x<120. || x>5643.){return base;}
    let aa=max(.055,.55*span);
    let center=cross_deck-1247.2;
    if(abs(center)<22.){
        let along_lane=p.x-.14767*center;
        let mark=abs(along_lane-155.8-150.71*round((along_lane-155.8)/150.71));
        let edge=max(mark-36.4,abs(center)-5.);
        let dash=1.-smoothstep(-aa,aa,edge);
        let trim=1.-smoothstep(1.65-aa,1.65+aa,edge);
        let lane=1.-smoothstep(12.5-aa,12.5+aa,abs(center));
        let wear=clamp(.65+.72*base.g,.66,1.);
        let yellow=vec3f(.63,.34,.043)*wear;
        let enamel=mix(mix(yellow,vec3f(.013,.016,.02),trim),vec3f(.6,.61,.56)*wear,dash);
        let edge_coat=mix(vec3f(.014,.018,.022),enamel,lane);
        let blend=(1.-smoothstep(3.,7.,span))*(1.-smoothstep(17.,22.,abs(center)));
        return mix(base,edge_coat,blend);
    }
    if(span>2.){return base;}
    let gap=select(min(abs(x-2490.),abs(x-4963.)),abs(x-2191.),port);
    let fade=smoothstep(61.,66.,gap)*(1.-smoothstep(.45,2.,span));
    if(fade<=0.){return base;}
    if(y< -34.){
        let phase=abs(fract((p.x-119.)/75.35)-.5);
        let red=1.-smoothstep(.25-aa/75.35,.25+aa/75.35,phase);
        let stripe=1.-smoothstep(4.-aa,4.+aa,abs(y+43.5));
        let pin=1.-smoothstep(1.45-aa,1.45+aa,abs(y+54.5));
        let enamel=mix(vec3f(.62,.62,.56),vec3f(.46,.047,.029),red);
        let painted=mix(mix(vec3f(.069,.083,.099),enamel,stripe),vec3f(.57,.58,.53),pin);
        return mix(base,painted,fade*smoothstep(-62.,-58.,y)*(1.-smoothstep(-38.,-34.,y)));
    }
    if(y>120.){return base;}
    let along=x-select(82.,0.,port);
    let short_ticks=abs(along-clamp(round((along-340.)/119.),0.,2.)*119.-340.);
    let aft_ticks=min(abs(along-1078.),abs(along-1697.));
    let forward_ticks=abs(along-clamp(round((along-3174.)/928.7),0.,2.)*928.7-3174.);
    let ticks=min(short_ticks,min(aft_ticks,forward_ticks));
    let tick=min(ticks,select(abs(x-2328.),1000.,port));
    let station=clamp(round((along-816.)/166.75),0.,7.);
    let narrow=abs(along-816.-station*166.75);
    let bars=min(max(tick-9.1,abs(y-54.)-54.),max(narrow-4.,abs(y-28.)-28.));
    let edge=min(abs(y)-6.1,bars);
    if(edge>8.){return base;}
    let coverage=1.-smoothstep(-aa,aa,edge);
    let border=1.-smoothstep(4.-aa,4.+aa,edge);
    let pigment=mix(vec3f(.62,.63,.56),base,smoothstep(1.,3.5,-edge));
    let undercoat=mix(vec3f(.065,.077,.091),vec3f(.009,.012,.016),border);
    return mix(base,mix(undercoat,pigment,coverage),fade*(1.-smoothstep(5.,8.,edge)));
}

fn deck_enamel(color:vec3f,fields:vec3f,span:f32)->vec3f{
    let d=(fields*255.-128.)*.05;
    let nearest=max(d.r,max(d.g,d.b));
    if(nearest< -4. || span>4.){return color;}
    let aa=clamp(.38*span,.115,1.25);
    let cover=smoothstep(vec3f(-aa),vec3f(aa),d);
    let white=vec3f(.59,.60,.55);
    let yellow=vec3f(.66,.367,.044);
    let red=vec3f(.45,.051,.031);
    let asphalt=vec3f(.066,.079,.092);
    let black=vec3f(.014,.017,.021);
    let keyline=mix(asphalt,black,smoothstep(-3.7,-1.3,d.r)*smoothstep(-3.5,-.4,d.g));
    let ground=mix(keyline,color,smoothstep(1.4,4.,-nearest));
    let pigment=mix(mix(mix(ground,yellow,cover.g),red,cover.b),white,cover.r);
    let wear=mix(.85,1.08,saturate(dot(color,vec3f(.65,.85,.45))));
    let strength=(1.-smoothstep(1.4,4.,span))*(1.-smoothstep(1.6,4.,nearest));
    return mix(color,pigment*wear,strength);
}

fn linear_paint(color:vec3f)->vec3f{
    return select(color/12.92,pow((color+.055)/1.055,vec3f(2.4)),color>vec3f(.04045));
}
fn ship_finish(low:Material,uv:vec2f,dx:vec2f,dy:vec2f,scale:vec2f,offset:vec2f,shift:vec2f,deck:bool)->Material{
    let gx=dx*scale;
    let gy=dy*scale;
    let span=max(length(gx),length(gy))*8192.;
    if(span>=5.){return low;}
    let margin=vec2f((span+1.)/8192.);
    let at=offset+clamp(uv*scale,margin,scale-margin);
    let weight=1.-smoothstep(1.,5.,span);
    let color=textureSampleGrad(detail_maps,surface_filter,at,4,gx,gy).rgb;
    let bump=textureSampleGrad(detail_maps,surface_filter,at+shift,4,gx,gy).rgb*2.-1.;
    var arm=low.arm;
    if(deck){
        arm=mix(arm,textureSampleGrad(detail_maps,surface_filter,at+2.*shift,4,gx,gy).rgb,weight);
    }
    return Material(mix(low.base,linear_paint(color),weight),mix(low.normal,bump,weight),arm);
}
fn deck_surface(uv:vec2f,dx:vec2f,dy:vec2f)->Material{
    let color=textureSampleGrad(deck_paint,surface_filter,uv,dx,dy);
    let relief_map=textureSampleGrad(deck_maps,surface_filter,uv,0,dx,dy);
    let finish=textureSampleGrad(deck_maps,surface_filter,uv,1,dx,dy);
    var normal=relief_map.rgb*2.-1.;
    var arm=finish.rgb;
    let size=vec2f(8192.,2048.);
    let span2=max(dot(dx*size,dx*size),dot(dy*size,dy*size));
    if(span2>=49.){return Material(color.rgb,normal,arm);}
    let span=sqrt(span2);
    var pigment=color.rgb;
    if(f.detail_layers>=5.){
        let hd=ship_finish(Material(pigment,normal,arm),uv,dx,dy,vec2f(1.,.25),vec2f(0.),vec2f(0.,.25),true);
        pigment=hd.base;
        normal=hd.normal;
        arm=hd.arm;
    }
    let enamel=deck_enamel(pigment,vec3f(color.a,relief_map.a,finish.a),span);
    var base=landing_stripes(enamel,uv*size,span);
    if(span<2.){
        let p=uv*size;
        let aa=max(.05,.5*span);
        let fade=1.-smoothstep(.45,2.,span);
        let lane=p.y+.15104*p.x;
        let station=clamp(round((p.x-238.35)/76.205),0.,69.);
        let lamp_x=238.35+station*76.205;
        let lamp=vec2f(p.x-lamp_x,p.y+.15104*lamp_x-select(950.15,1544.15,lane>1247.));
        let stud=p-vec2f(4072.19,1053.7);
        let row=round(stud.y/50.0093);
        let stagger=stud-vec2f(25.005*abs(row-2.*round(.5*row)),0.);
        let socket=stagger-round(stagger/50.0093)*50.0093;
        let lit=dot(lamp,lamp)<30.25;
        let q=select(socket,lamp,lit);
        let r=length(q);
        let plates=p-vec2f(4060.,1071.63);
        let delta=plates-vec2f(200.,100.)*round(plates/vec2f(200.,100.));
        let seams=abs(delta);
        let joint=1.-smoothstep(.06,.26+aa,min(seams.x,seams.y));
        let bevel=sign(delta)*smoothstep(vec2f(0.),vec2f(.16+aa),seams)*
            (1.-smoothstep(vec2f(.16),vec2f(.48+aa),seams));
        normal=normalize(normal+vec3f(-bevel.x,bevel.y,0.)*(.46*fade));
        base*=1.-.38*joint*fade;
        if(r<5.5){
            let ring=1.-smoothstep(2.8-aa,2.8+aa,r);
            let inner=1.-smoothstep(2.05-aa,2.05+aa,r);
            let rim=1.-smoothstep(.08,.27+aa,abs(r-2.42));
            let spoke=min(abs(q.x+q.y),abs(q.x-q.y))*.7071;
            let bar=1.-smoothstep(.15,.35+aa,spoke);
            let steel=vec3f(.18,.19,.20);
            let recess=mix(vec3f(.006,.008,.011),steel,bar);
            let lens=vec3f(.89,.63,.18)*(.92+.08*cos(8.*q.x));
            let core=select(recess,lens,lit);
            let hardware=mix(vec3f(.021,.024,.028)+steel*rim,core,inner);
            let mask=fade*(1.-smoothstep(3.,5.5,r));
            let bed=select(base,vec3f(.069,.083,.099),lit || (base.g<.05 && abs(lane-1247.)>24.));
            base=mix(base,mix(bed,hardware,ring),mask);
            arm=mix(arm,vec3f(.86,select(.39,.21,lit),.8*(1.-inner)),ring*fade);
            let lip=clamp((r-2.42)*5.,-1.,1.)*(1.-smoothstep(.18,.52+aa,abs(r-2.42)));
            let dome=select(0.,.13*inner,lit);
            let metal_normal=normalize(vec3f(q.x,-q.y,0.)*(.36*lip+dome)+vec3f(0.,0.,1.));
            normal=normalize(mix(normal,metal_normal,fade*(1.-smoothstep(2.8,3.2,r))));
        }
        if(p.x>1760. && p.x<2070. && p.y>725. && p.y<835.){
            let i=clamp(round((p.x-1797.)/118.),0.,2.);
            let offset=p-vec2f(1815.+118.*i,792.-16.*i);
            let axis=normalize(vec2f(1.,-.136));
            let arrow=vec2f(dot(offset,axis),abs(dot(offset,vec2f(-axis.y,axis.x))));
            let leg=vec2f(-32.,28.);
            let d=length(arrow-leg*saturate(dot(arrow,leg)/dot(leg,leg)));
            let gold=1.-smoothstep(2.5-aa,2.5+aa,d);
            let marking=mix(vec3f(.068,.081,.097),vec3f(.77,.425,.045),gold);
            base=mix(base,marking,fade*(1.-smoothstep(5.,8.,d)));
        }
    }
    return Material(base,normal,arm);
}

fn carrier_origin(index:u32)->vec3f{
    let p=ship.berths[index].xy-f.region;
    return vec3f(p.x,0.,p.y);
}

fn deck_motion(p:vec3f,part:u32,origin:vec3f,index:u32)->vec3f{
    if(part==5u && f.scene.catapult.y==f32(index)){return p-vec3f(0.,0.,clamp(f.scene.catapult.z,0.,101.));}
    if(part!=5u || part!=u32(f.scene.wheels.w) || f.scene.impact.y>0.){return p;}
    let jet=f.model[3].xyz-origin;
    if(abs(jet.z)>500.){return p;}
    let nose=jet-ship.nose_wheel*f.model[2].xyz;
    return p-vec3f(0.,0.,clamp(ship.shuttle_z-nose.z,0.,101.));
}

fn hook_seat()->vec3f{
    let tip=f.model[3].xyz+ship.hook*f.model[2].xyz;
    return vec3f(tip.x,max(20.102,tip.y-2.68),tip.z);
}

fn tailhook(p:vec3f,n:vec3f,part:u32)->Articulated{
    let jet=f.model[3].xyz;
    let a=jet-carrier_origin(0u);
    let b=jet-carrier_origin(1u);
    let approach=select(a,b,abs(b.z)<abs(a.z));
    let down=smoothstep(.2,1.,f.scene.gear)*(1.-smoothstep(75.,160.,abs(approach.x)))*
        smoothstep(-65.,-46.,approach.z)*(1.-smoothstep(1150.,1250.,approach.z));
    let caught=f.scene.wheels.w>=1. && f.scene.wheels.w<=4.;
    let deploy=select(down,1.,caught);
    let pivot=vec3f(0.,-.66,3.08);
    let inverse=transpose(mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz));
    let seat=mix(vec3f(0.,-.59,6.54),inverse*(hook_seat()-jet),deploy);
    let joint=vec3f(0.,.145,.06);
    let shaft=seat+joint-pivot;
    let axis=normalize(shaft);
    let right=normalize(cross(vec3f(0.,1.,0.),axis));
    let basis=mat3x3f(right,cross(axis,right),axis);
    if(part==15u){return Articulated(seat+p,n,right);}
    return Articulated(pivot+basis*vec3f(p.xy,p.z*length(shaft)),basis*n,right);
}

fn rope_path(u:f32,hook:vec2f)->vec3f{
    let t=abs(u);
    let span=11.116-sign(u)*hook.x;
    let length_m=length(vec2f(span,hook.y));
    let d=t*length_m;
    let age=f.scene.pendant.x;
    let bend=.095/length_m;
    let along=(sqrt(t*t+bend*bend)-bend)/(sqrt(1.+bend*bend)-bend);
    let x=hook.x*(1.-along)+11.116*u+.075*(1.-t)*u/sqrt(u*u+bend*bend)*smoothstep(0.,5.,hook.y);
    let wave=saturate(age*270./span);
    let pull=mix(max(0.,1.-t/max(.001,wave)),1.-along,wave*wave);
    let load=saturate(f.scene.pendant.z/65.);
    let sag=min(.068,9.81*length_m*length_m/(8.*mix(95.,310.,load)*mix(95.,310.,load)));
    let kick=.13*saturate(f.scene.pendant.y/80.)*exp(-4.8*age)*sin(47.*age-.32*d)*sin(3.141593*t)*smoothstep(0.,.025,age-d/270.);
    let y=max(.034,.102-4.*sag*t*(1.-t)+kick);
    return vec3f(x,y,-hook.y*pull);
}

fn rope_vertex(p:vec3f,n:vec3f,uv:vec2f,part:u32,origin:vec3f)->Varyings{
    let z=-ship.wire_spacing*f32(part-1u);
    let h=hook_seat()-origin;
    let u=p.x/11.116;
    var center=vec3f(p.x,.102-.025*(1.-u*u),0.);
    var tangent=vec3f(1.,0.,0.);
    var travel=p.x;
    if(part==u32(f.scene.wheels.w) && f.scene.impact.y<=0. && abs(h.z)<500.){
        let hook=vec2f(clamp(h.x,-11.,11.),max(0.,z-h.z));
        center=rope_path(u,hook);
        tangent=normalize(rope_path(u+.0001,hook)-rope_path(u-.0001,hook));
        travel=u*length(vec2f(11.116-sign(u)*hook.x,hook.y));
    }
    let side=normalize(cross(tangent,vec3f(0.,1.,0.)));
    let normal=n.y*cross(side,tangent)+n.z*side;
    let point=origin+vec3f(0.,20.,z)+center+.032*normal;
    return Varyings(f.vp*vec4f(point,1),point,normal,vec4f(1.),vec3f(travel,0.,0.),uv,vec4f(tangent,1.),vec3f(13.,1.,1.));
}

fn carrier_light_space(p:vec3f)->vec3f{
    let q=p-vec3f(18.,17.,-132.);
    return vec3f(dot(q,f.scene.ship_x.xyz),dot(q,f.scene.ship_y.xyz),.5-dot(q,f.scene.ship_depth.xyz));
}

@vertex fn cast_static(@location(0) p:vec3f)->@builtin(position) vec4f{
    return vec4f(carrier_light_space(p),1.);
}

fn carrier_shadow(p:vec3f)->f32{
    if(p.y>72.){return 1.;}
    var delta=vec3f(1e6);
    for(var i=0u;i<select(2u,4u,f.scene.catapult.x>0.);i++){
        let d=p-carrier_origin(i);
        if(abs(d.x)<=200. && abs(d.z+132.)<=360.){delta=d;}
    }
    if(delta.x>200.){return 1.;}
    let light=carrier_light_space(delta);
    if(any(abs(light.xy)>vec2f(1.))){return 1.;}
    let uv=.5+light.xy*vec2f(.5,-.5);
    return textureSampleCompareLevel(carrier_depth,shadow_filter,uv,min(1.,light.z-.0005));
}

fn paint_maps(m:texture_2d_array<f32>,uv:vec2f,dx:vec2f,dy:vec2f)->Material{
    let color=textureSampleGrad(m,surface_filter,uv,0,dx,dy).rgb;
    let base=linear_paint(color);
    let normal=textureSampleGrad(m,surface_filter,uv,1,dx,dy).rgb*2.-1.;
    let arm=textureSampleGrad(m,surface_filter,uv,2,dx,dy).rgb;
    return Material(base,normal,arm);
}

// Lamps along the deck, bright only at night. They widen with distance, so a
// line of them still shows from far out on an approach.
fn deck_lights(p:vec3f,n:vec3f,paint:vec3f,footprint:f32)->vec3f{
    if(f.light.w<=0. || n.y<.7){return vec3f(0.);}
    let q=p.xz-floor(p.xz/vec2f(24.,15.)+.5)*vec2f(24.,15.);
    let d2=dot(q,q);
    let size=max(.14,.6*footprint);
    let lamp=exp(-d2/(size*size))*min(1.,.03/(size*size)+.05);
    return vec3f(1.,.72,.36)*f.light.w*(2.6*lamp+paint*.5/(1.+1.2*d2));
}

fn deck_occlusion(p:vec3f)->f32{
    var shade=1.;
    if(f.scene.impact.y<=0.){shade=contact_shade(p,f.model,f.scene.gear);}
    if(f.scene.catapult.w>=0.){
        let model=f.scene.fighters[u32(f.scene.catapult.w)];
        shade*=contact_shade(p,model,model[0].w);
    }
    return shade;
}
fn contact_shade(p:vec3f,model:mat4x4f,gear:f32)->f32{
    let delta=model[3].xyz-p;
    if(dot(delta,delta)>400.){return 1.;}
    let q=vec2f(abs(dot(delta,model[0].xyz)),-dot(delta,model[2].xyz));
    let belly=(q-vec2f(0.,1.))/vec2f(4.1,6.8);
    let main=(q-vec2f(1.304,1.53))/vec2f(.46,.66);
    let nose=(q-vec2f(.16,-ship.nose_wheel))/vec2f(.33,.48);
    let tires=exp(-min(dot(main,main),dot(nose,nose)))*gear*(1.-smoothstep(2.6,3.2,delta.y));
    return 1.-.39*exp(-dot(belly,belly))*(1.-smoothstep(2.5,10.,delta.y))-.49*tires;
}

// Dark steel with red recognition bands across the deck, hull and island.
fn hostile_livery(paint:vec3f,p:vec3f,finish:f32)->vec3f{
    let aligned=normalize(vec2f(1.,.151));
    let q=vec2f(dot(p.xz,aligned),dot(p.xz,vec2f(-aligned.y,aligned.x)))+vec2f(1.62,133.);
    let grey=dot(paint,vec3f(.3,.59,.11));
    let steel=mix(paint,vec3f(grey),.6)*vec3f(.62,.56,.56);
    var band=false;
    if(finish==10.){band=abs(q.y+128.)<13. || abs(q.y-139.)<9.;}
    else if(finish==11.){band=p.y>10. && p.y<14.5;}
    else{band=q.x>19. && q.y>8. && q.y<48. && p.y>31. && p.y<35.;}
    return select(steel,vec3f(.5,.035,.02)*(.55+1.1*grey),band);
}
