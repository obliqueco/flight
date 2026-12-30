fn breach_at(right:bool)->vec2f{
    let holes=f.scene.fragments[0][0];
    return select(holes.xy,holes.zw,right);
}

fn breach_size(stage:u32)->f32{
    return .155+.283*f32(min(3u,stage)-1u);
}

fn tear_node(i:f32,side:f32)->f32{
    let key=vec2f(i%32.,side*19.3);
    let split=hash(key);
    return .74+.37*split+.22*hash(floor(key/4.)+8.)+.19*step(.88,split);
}

fn tear_point(i:f32,side:f32,radius:f32)->vec2f{
    let angle=i*.19634954;
    let q=vec2f(cos(angle),sin(angle))*tear_node(i,side)*radius;
    return vec2f(q.x*1.22,q.y+.19*q.x);
}

fn root_edge(z:f32)->f32{
    return 2.49-.065*abs(z)-.004*z*z;
}

fn root_seam(i:f32)->f32{
    return -1.06+(i+.73*(hash(vec2f(i,19.2))-.5))*.124;
}

fn folded_skin(p:vec3f)->vec3f{
    let side=sign(p.x);
    let face=sign(p.y);
    let i=abs(p.x)-1.;
    let band=abs(p.y)-1.;
    let stage=wing_stage(side>0.);
    let key=vec2f(i+side*36.,face*8.3);
    let bend=hash(key);
    let end=hash(key+123.);
    let tip=max(0.,band-1.);
    let u=mix(p.z,mix(.08,.92,end),tip*(.18+.78*bend));
    let lift=tip*(.15+.85*bend*bend);
    if(stage==4u){
        let z=mix(root_seam(i),root_seam(i+1.),u)+tip*(end-.36)*.136;
        let x=root_edge(z)-.14+band*.098+tip*(.38*end*end+.05*bend);
        let y=.165-.026*z+face*(.048+band*.012+lift*.31-tip*.074);
        return vec3f(side*x,y,z);
    }
    let radius=breach_size(stage);
    let origin=breach_at(side>0.);
    let a=tear_point(i,side,radius);
    let b=tear_point(i+1.,side,radius);
    let mid=origin+(a+b)*.5;
    if(mid.x<2.43 || mid.x>5.98 || mid.y<.96*mid.x-3.57 || mid.y>2.98){
        return vec3f(0.);
    }
    let scale=.035+.135*radius;
    let along=normalize(a+b);
    let crease=vec3f(.61,.05,-.15-.63*end)[u32(band)];
    let q=origin+mix(a,b,u)+scale*(along*crease+tip*vec2f(-along.y,along.x)*(bend-.45)*.52);
    let leading=.96*q.x-3.6;
    let chord=saturate((q.y-leading)/max(.3,2.982-leading));
    let thickness=.19-.02225*q.x+.021*max(0.,3.-q.x);
    let shape=(.67+.33*smoothstep(0.,.05,chord))*(1.-.49*pow(saturate((chord-.39)/.61),1.75));
    let raised=scale*(lift*1.15+.13*band-.16);
    return vec3f(side*q.x,.126-.0076*q.x+face*(thickness*shape+raised),q.y);
}

fn damaged_part(part:f32)->bool{
    return part>=0. && part<10. && f.scene.impact.y==0. && f.scene.damage>0.;
}

fn torn_edge(p:vec3f)->vec2f{
    let stage=wing_stage(p.x>0.);
    if(stage==0u || abs(p.x)<2. || p.z< -2.2 || p.z>3.){return vec2f(1.);}
    if(stage==4u){
        let d=abs(root_edge(p.z)-abs(p.x))+.52*abs(p.y-.165+.026*p.z);
        let split=abs(p.z-root_seam(round((p.z+1.06)/.124)));
        return vec2f(d+.5*max(0.,-1.06-p.z)-.065,split);
    }
    let delta=vec2f(abs(p.x),p.z)-breach_at(p.x>0.);
    let q=vec2f(delta.x/1.22,delta.y-.19*delta.x/1.22);
    let r=length(q);
    let size=breach_size(stage);
    if(r>size*1.54+.31){return vec2f(1.);}
    let polar=fract(atan2(q.y,q.x)*.15915494)*32.;
    let i=floor(polar);
    let a=tear_node(i,sign(p.x));
    let b=tear_node(i+1.,sign(p.x));
    let gap=r-size*a*b/mix(b,a,fract(polar));
    if(gap<0.){discard;}
    let crack=abs(fract(polar+.5)-.5)*r*.19635+.016*hash(vec2f(round(polar)%32.,3.2));
    return vec2f(gap,crack);
}

fn ragged_paint(p:vec3f,edge:vec2f,pixel:f32,base:vec3f,arm:vec3f)->Material{
    let grit=noise(p.xz*92.)-.5;
    let flake=noise(p.xz*28.)-.5;
    let split=edge.y+.012*flake+.024*edge.x;
    let width=.003+min(.009,pixel*.26);
    let d=edge.x+.045*grit+.052*flake;
    let fissure=(1.-smoothstep(.003,.003+width,split))*(1.-smoothstep(.03,.19,d));
    let scuff=1.-smoothstep(.014,.104,d);
    let primer=1.-smoothstep(.017,.059,d);
    let raw=1.-smoothstep(.013,.021+width,d);
    let ash=mix(base,vec3f(.022,.019,.014),scuff*.88);
    let undercoat=mix(ash,vec3f(.37,.262,.099)*(.82+.38*flake),primer);
    let paint=mix(undercoat,vec3f(.58,.61,.65)*(.88+.43*grit),raw)*(1.-.87*fissure);
    return Material(paint,vec3f(0.),mix(arm,vec3f(.76,.77-.44*raw,.77*raw),max(fissure,scuff)));
}

fn near_exhaust(p:vec3f,output:f32)->bool{
    return output<1. && p.z>2.3 && abs(p.x)<2.45 && abs(p.y)<1.42;
}

fn burnt_coating(p:vec3f,loss:f32,pixel:f32,base:vec3f,arm:vec3f)->Material{
    let q=vec2f(abs(p.x)-1.04,p.y);
    let axis=atan2(q.x,q.y);
    let uv=vec2f(axis+sign(p.x)*8.,p.z);
    let grain=(noise(uv*vec2f(72.,33.))-.5)*(1.-smoothstep(.018,.075,pixel));
    let stream=noise(uv*vec2f(21.,1.8))-.5;
    let plume=noise(uv*vec2f(4.6,1.7))-.5;
    let reach=5.46-1.86*loss+1.27*plume+.63*stream;
    let casing=(1.-smoothstep(.77,1.32,length(q)+.27*plume))*smoothstep(.035,.49,abs(p.x));
    let stain=casing*smoothstep(reach-.67,reach+1.04,p.z+.36*grain);
    let heat=stain*loss*(1.-.37*smoothstep(5.72,7.,p.z));
    let oxide=smoothstep(.04,.51,heat*(1.+.36*plume));
    let soot=smoothstep(.22,1.07,heat*(.93+.26*grain+.38*stream+.41*plume));
    let patina=mix(vec3f(.089,.064,.075),vec3f(.197,.081,.028),smoothstep(.18,.43,heat+.2*stream));
    let char=vec3f(.012,.011,.012)*(.76+.64*grain+.42*stream);
    let coat=mix(base,base*.38+patina*.63,oxide);
    let carbon=mix(coat,char,soot*.91);
    let surface=mix(arm,vec3f(.91,.51,.53),oxide);
    return Material(carbon,vec3f(0.),mix(surface,vec3f(.63,.92,.026),soot));
}

struct FuelFilm {
    wet:f32,
    rim:f32,
    slope:vec2f,
    puncture:f32,
}

fn fuel_film(p:vec3f,pixel:f32)->FuelFilm{
    let right=p.x>0.;
    let stage=wing_stage(right);
    let flow=f.scene.fragments[0][1];
    let wing=abs(p.x)>select(2.38,2.02,stage==4u);
    var origin=vec2f(0.,-.65);
    var amount=1.;
    if(wing){
        if(stage==0u || p.z>4.5 || abs(p.y)>.4){return FuelFilm();}
        origin=select(breach_at(right),vec2f(2.28,1.6),stage==4u);
        origin.x*=sign(p.x);
        amount=.37+.63*saturate(select(flow.z,flow.w,right));
    }else if((u32(f.scene.damage)&64u)==0u || abs(p.y)<.25){
        return FuelFilm();
    }
    let speed=length(flow.xy);
    let dir=select(vec2f(0.,1.),flow.xy/max(speed,.01),speed>2.);
    let crosswind=vec2f(dir.y,-dir.x);
    let delta=p.xz-origin;
    let along=dot(dir,delta);
    let across=dot(crosswind,delta);
    let shear=1.-exp(-.009*speed);
    let reach=.18+shear*select(6.3,3.55,wing);
    if(along< -.23 || along>reach || abs(across)>.56){return FuelFilm();}
    let grit=noise(p.xz*81.)-.5;
    let flutter=noise(p.xz*12.)-.5;
    let pool=length(delta)+.055*flutter+.026*grit;
    let puncture=select(1.-smoothstep(.034,.05+pixel,pool),0.,wing);
    let wet=(1.-smoothstep(.064,.19,pool))*(1.-.46*shear);
    let run=max(0.,along);
    let spread=(1.-exp(-3.8*run))*(.285-.12*shear+.046*run);
    let braid=(noise(vec2f(run*1.9,origin.x+3.7))-.5)*.064;
    let lanes=vec4f(-.81,-.14,.28,.93)*spread+vec4f(-.01,.021,.015,-.03)+braid;
    let u=run/(reach*vec4f(.61,1.,.83,.37));
    let width=vec4f(.031,.072,.038,.022)*(.94+.25*flutter)*(1.-.84*saturate(u));
    let x=vec4f(across+.018*flutter+.007*grit)-lanes;
    let aa=vec4f(.003+min(.035,pixel*.42));
    let start=smoothstep(-.06,.07,along);
    let tail=start*(1.-smoothstep(vec4f(.54),vec4f(1.),u+.057*grit));
    let lines=tail*(1.-smoothstep(width-aa,width+aa,abs(x)));
    let film=max(max(lines.x,lines.y),max(lines.z,lines.w));
    let lip=lines*smoothstep(width*.23,width+aa,abs(x));
    let glint=dot(lip,vec4f(1.))*(.72+.54*flutter+.26*grit);
    let ripple=noise(vec2f(across*53.,along*4.-f.eye.w*shear*8.))-.5;
    let slope=crosswind*(dot(lip,sign(x))*.25+.084*ripple*film);
    return FuelFilm(amount*max(film,wet),saturate(glint),slope,puncture);
}
