fn water_flux(cell:vec2i,center:vec4f)->vec3f{
    let other=water_load(cell);
    let depth=min(center.a,other.a);
    return vec3f((other.rg-center.rg)*depth,other.b);
}

fn pressure_fronts(p:vec2f,range:f32)->vec4f{
    var sum=vec4f(0.);
    for(var i=0u;i<u32(f.scene.water_motion.z);i++){
        let origin=f.scene.wakes[i][0];
        let path=f.scene.wakes[i][1];
        let delta=p-origin.xy;
        let reach=17.+9.*origin.z+path.z/6.;
        if(dot(delta,delta)>reach*reach){continue;}
        var t=origin.z;
        var normal=delta;
        var weight=origin.w;
        var radius=2.+8.4*t;
        var width=2.65+.66*t;
        if(path.z>0.){
            let along=dot(delta,path.xy);
            let offset=along*path.w;
            if(abs(offset)>=1./6.){continue;}
            t-=offset;
            normal-=along*path.xy;
            weight*=.155*(1.-smoothstep(0.,1./6.,abs(offset)));
            radius=3.8+7.4*t;
            width=1.86+.57*t;
        }else{
            weight*=1.9/(1.+1.42*t);
        }
        if(t<=0.){continue;}
        let r=sqrt(dot(normal,normal)+.001);
        if(abs(r-radius)>3.*width+.61){continue;}
        let drift=p-.053*f.scene.water_motion.xy;
        let eddy=sea_noise(drift,vec2f(682.))-.5;
        let ruffle=sea_noise(drift.yx,vec2f(1670.))-.5;
        let x=(r-radius+.81*eddy+.39*ruffle)/width;
        if(abs(x)>3.){continue;}
        let emergence=smoothstep(.0,select(.12,.48,path.z>0.),t);
        let fade=emergence*(1.-smoothstep(2.65,4.82,t))*(1.-smoothstep(220.,610.,range));
        let envelope=max(0.,1.-x*x/9.);
        let amp=weight*fade*envelope*envelope*(1.+.53*eddy+.34*ruffle)/(1.+.74*t);
        let phase=x*2.91+.64*t;
        let crest=cos(phase);
        let slope=amp*(2.91*sin(phase)*envelope+.667*x*crest)/width;
        let height=amp*crest*envelope;
        let spill=smoothstep(.04,.46,abs(slope)+.66*max(0.,height));
        let foam=spill*.84+abs(amp)*.66*(1.-smoothstep(.15,1.93,x));
        sum+=vec4f(height,normal*(slope/r),foam);
    }
    return sum;
}

fn return_waves(p:vec2f,pixel:f32,dist:f32)->vec3f{
    if(f.scene.water_motion.w==0. || pixel>=.15 || dist>=32.){return vec3f(0.);}
    let cell=vec2i(floor(p*.2)-floor(f.eye.xz*.2+.5))+4;
    if(any(cell<vec2i(0)) || any(cell>=vec2i(8))){return vec3f(0.);}
    let indices=vec4u(f.scene.splash_tiles[cell.y*8+cell.x]);
    var sum=vec3f(0.);
    for(var i=0;i<4;i++){
        if(indices[i]==0u){break;}
        let hit=f.scene.splashes[indices[i]-1u];
        let d=p-hit.xy;
        let t=hit.z;
        let r=sqrt(dot(d,d)+.00001);
        let radius=.052+(.71+.39*hit.w)*t;
        let phase=(r-radius)/(.068+.081*t);
        let packet=max(0.,1.-.127*phase*phase);
        let energy=hit.w*smoothstep(0.,.031,t)*(1.-smoothstep(.3,1.,t));
        let slope=.47*energy*packet*packet*sin(3.21*phase-1.67*t)/(1.+3.91*t);
        let head=(1.-smoothstep(.013,.14+.17*t,r))*(1.-smoothstep(.1,.45,t));
        sum+=vec3f(d*(slope/r),energy*(.82*head+.29*packet*packet));
    }
    let fade=1.-smoothstep(13.,17.,max(abs(p.x-f.eye.x),abs(p.y-f.eye.z)));
    return sum*fade*(1.-smoothstep(.018,.15,pixel))*(1.-smoothstep(18.,32.,dist));
}
