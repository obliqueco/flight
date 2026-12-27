@group(0) @binding(7) var noise_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(8) var shapes: texture_3d<f32>;
@group(0) @binding(9) var light_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(10) var sunlight: texture_3d<f32>;
@group(0) @binding(11) var air_out: texture_storage_3d<rgba16float,write>;
@group(0) @binding(12) var air: texture_3d<f32>;
@group(0) @binding(27) var air_history: texture_3d<f32>;

const period = 16384.;
const weather_span = 40960.;
const base = 670.;
const thickness = 2010.;
const cloud_extinction = .017;
const far_air = 18000.;

fn lattice(q:vec3i, frequency:i32)->vec3f {
    let p=vec3u((q+frequency)%frequency);
    var v=p*vec3u(1597334677,3812015801,2798796415);
    v=(v.x^v.y^v.z)*vec3u(2246822519,3266489917,668265263);
    v=(v^(v>>vec3u(16)))*vec3u(2246822519);
    return vec3f(v^(v>>vec3u(13)))*(1./4294967296.);
}

fn value3(p:vec3f, frequency:i32)->f32 {
    let w=p*f32(frequency);
    let i=vec3i(floor(w));
    let a=smoothstep(vec3f(0),vec3f(1),fract(w));
    let l=vec4f(lattice(i,frequency).x,lattice(i+vec3i(0,1,0),frequency).x,
                lattice(i+vec3i(0,0,1),frequency).x,lattice(i+vec3i(0,1,1),frequency).x);
    let r=vec4f(lattice(i+vec3i(1,0,0),frequency).x,lattice(i+vec3i(1,1,0),frequency).x,
                lattice(i+vec3i(1,0,1),frequency).x,lattice(i+vec3i(1),frequency).x);
    let m=mix(l,r,a.x);
    let n=mix(m.xz,m.yw,a.y);
    return mix(n.x,n.y,a.z);
}

fn cells(p:vec3f, frequency:i32)->f32 {
    let w=p*f32(frequency);
    let i=vec3i(floor(w));
    var nearest=1.;
    for(var z=-1;z<=1;z++){
        for(var y=-1;y<=1;y++){
            for(var x=-1;x<=1;x++){
                let o=vec3i(x,y,z);
                let delta=vec3f(o)+.1+.8*lattice(i+o,frequency)-fract(w);
                nearest=min(nearest,dot(delta,delta));
            }
        }
    }
    return 1.-sqrt(nearest);
}

@compute @workgroup_size(4,4,4)
fn weather_noise(@builtin(global_invocation_id) id:vec3u) {
    let p=(vec3f(id)+.5)/vec3f(textureDimensions(noise_out));
    let broad=value3(p,4);
    let medium=value3(p,8);
    let fine=.55*value3(p,16)+.3*value3(p,32)+.15*value3(p,64);
    let billow=.68*cells(p,8)+.32*cells(p,16);
    textureStore(noise_out,id,vec4f(.53*broad+.27*medium+.2*fine,billow,fine,broad));
}

fn moving(p:vec3f)->vec3f {
    return p-vec3f(f.drift.x,0.,f.drift.y);
}

fn cloud_density(p:vec3f,h:f32,dist:f32)->f32 {
    let uvw=p/weather_span+vec3f(.36,.53,.71);
    let front=textureSampleLevel(shapes,linear_repeat,vec3f(uvw.x,.37,uvw.z),0.);
    let warp=(front.rbg-.5)*vec3f(.11,.043,.075);
    let large=textureSampleLevel(shapes,linear_repeat,uvw*vec3f(3.,2.,2.)+warp,0.);
    let offset=(large.gbr-.5)*vec3f(.029,.012,.024)+h*vec3f(-.009,0.,-.004);
    let q=uvw+offset;
    let form=textureSampleLevel(shapes,linear_repeat,q*vec3f(7.,5.5,9.),0.);
    let shaped=.61*large.r+.205*form.r+.12*form.g+.065*front.r+.34*(front.a-.5);
    let bottom=.09+.135*(large.b-.5)+.08*(form.g-.5)+.12*(front.g-.5);
    let top=clamp(.61+.21*(large.g-.5)+.21*(form.a-.5)+.165*(large.a-.5)+.56*(front.g-.5),.32,.99);
    let profile=smoothstep(bottom,bottom+.147,h)*(1.-smoothstep(.32*top,top,h));
    // Cover fills the gaps between clouds until they join into one layer.
    let edge=shaped-.464+.34*f.sky.x-.21*(1.-profile);
    let coverage=smoothstep(-.052,.05,edge);
    if(coverage==0. || profile==0.){return 0.;}
    let fine=textureSampleLevel(shapes,linear_repeat,q*vec3f(13.,15.,17.)+.035*form.brg,0.);
    var erosion=.145*(fine.r-.5)+.085*(fine.g-.52);
    let detail=1.-smoothstep(2600.,20600.,dist);
    if(detail>0.){
        let wisp=textureSampleLevel(shapes,linear_repeat,uvw*vec3f(25.,42.,37.)+fine.rbg*.062,0.);
        erosion+=detail*(.14*(wisp.b-.5)+.095*(wisp.g-.5));
    }
    let density=smoothstep(-.008,.103,edge+erosion);
    return density*profile*coverage;
}

fn cloud_lod(p:vec3f,h:f32,dist:f32)->f32 {
    if(dist<=4000.){return cloud_density(p,h,dist);}
    let inset=.5/f32(textureDimensions(sunlight).z);
    let uvw=vec3f(p.xz/weather_span,clamp(h,inset,1.-inset));
    let mass=textureSampleLevel(sunlight,linear_repeat,uvw,0.).b;
    if(dist>=5600.){return mass;}
    return mix(cloud_density(p,h,dist),mass,smoothstep(4000.,5600.,dist));
}

@compute @workgroup_size(8,8)
fn sunlight_volume(@builtin(global_invocation_id) invocation:vec3u) {
    let id=invocation+vec3u(0u,8u*u32(f.sky.w),0u);
    let size=textureDimensions(light_out);
    let ground=(vec2f(id.xy)+.5)*weather_span/vec2f(size.xy);
    let dz=thickness/f32(size.z);
    var depth=0.;
    for(var i=i32(size.z)-1;i>=0;i--){
        var delta=0.;
        for(var j=0;j<4;j++){
            let h=(f32(i)+(f32(j)+.5)*.25)/f32(size.z);
            let y=base+thickness*h;
            let p=vec3f(ground.x,0.,ground.y)+f.key.xyz*(y/f.key.y);
            delta+=cloud_density(p,h,0.)*cloud_extinction*dz*.25/f.key.y;
        }
        let t=depth+.5*delta;
        let h=(f32(i)+.5)/f32(size.z);
        let point=vec3f(ground.x,base+h*thickness,ground.y);
        let mass=cloud_density(point,h,11000.);
        let fog=sea_fog(vec3f(ground.x,850.*h,ground.y));
        textureStore(light_out,vec3i(vec2i(id.xy),i),vec4f(exp(-t),exp(-.18*t),mass,sqrt(fog*700.)));
        depth+=delta;
    }
}

fn illumination(p:vec3f)->vec2f {
    let uv=(p.xz-f.key.xz*(p.y/f.key.y))/weather_span;
    let inset=.5/f32(textureDimensions(sunlight).z);
    let h=clamp((p.y-base)/thickness,inset,1.-inset);
    return textureSampleLevel(sunlight,linear_repeat,vec3f(uv,h),0.).rg;
}

fn terrain_light(p:vec3f)->f32 {
    let shadow=textureSampleLevel(relief,linear_repeat,p.xz/period+.50048828125,0.).g*2040.-subsidence(p.xz);
    return mix(smoothstep(-24.,0.,p.y-shadow),1.,tile_fade(p.xz));
}

fn direct_light(p:vec3f)->f32 {
    let visibility=illumination(moving(p));
    // No direct sun, and so no glint, gets through full overcast.
    return .045*(1.-gloom(p.y))+(1.-.045)*dot(visibility,vec2f(.72,.28))*terrain_light(p);
}

fn phase(mu:f32,g:f32)->f32 {
    let denom=1.+g*g-2.*g*mu;
    return (1.-g*g)/(denom*sqrt(denom));
}

fn sea_fog(p:vec3f)->f32 {
    let banks=textureSampleLevel(shapes,linear_repeat,p*vec3f(2.,7.,2.)/period+.32,0.);
    let streak=textureSampleLevel(shapes,linear_repeat,p*vec3f(6.,15.,6.)/period,0.);
    let coverage=smoothstep(.39,.71,banks.r+.32*(streak.r-.5));
    return (.00009+.0013*coverage)*exp(-max(p.y,0.)/(82.+150.*coverage));
}

fn fog_lod(p:vec3f,dist:f32)->f32 {
    if(dist<=1500.){return sea_fog(p);}
    let inset=.5/f32(textureDimensions(sunlight).z);
    let uvw=vec3f(p.xz/weather_span,clamp(p.y/850.,inset,1.-inset));
    let fog=textureSampleLevel(sunlight,linear_repeat,uvw,0.).a;
    let density=fog*fog/700.;
    if(dist>=2200.){return density;}
    return mix(sea_fog(p),density,smoothstep(1500.,2200.,dist));
}

fn cloud_light(h:f32,light:vec2f,sunlit:f32,forward:f32,mu:f32)->vec3f {
    let dull=f.sky.x*f.sky.x*(1.-smoothstep(.2,.85,h));
    let ambient=mix(mix(vec3f(.058,.105,.193),vec3f(.34,.49,.73),saturate(h*1.3)),vec3f(.074,.088,.102),dull);
    let silver=.098*light.y*forward+.015*phase(mu,.83)*light.x;
    let bounce=.25*light.y*(1.-light.x);
    // Thick storm cloud is a little darker, even where the sun reaches it.
    let deep=1.-.3*f.sky.x*f.sky.x;
    return ambient*f.ambient.rgb*mix(1.,deep,.7)+deep*vec3f(1.,.827,.607)*f.light.rgb*(1.42*sunlit+silver+bounce);
}

fn distant_clouds(eye:vec3f,d:vec3f,mu:f32,forward:f32,jitter:f32)->vec4f {
    let top=eye.y-base-thickness;
    let slope=-d.y;
    if(slope<.01 || top<=0.){return vec4f(0,0,0,1);}
    let start=max(far_air,top/slope);
    let stop=min(78000.,(top+thickness+490.)/slope);
    var result=vec4f(0,0,0,1);
    if(stop<=start){return result;}
    let count=clamp(ceil((stop-start)/135.),10.,80.);
    let step=(stop-start)/count;
    let haze=mix(vec3f(.23,.4,.63)*f.ambient.rgb,vec3f(.85,.705,.56)*f.light.rgb,pow(saturate(mu),4.));
    for(var i=0.;i<count;i+=1.){
        if(result.a<.009){break;}
        let t=start+(i+.29+.42*fract(jitter+.618034*i))*step;
        let delta=t-far_air;
        let warp=textureSampleLevel(shapes,linear_repeat,vec3f(d.xz*t*.000009,.63),0.).ra-.5;
        let shift=(warp-vec2f(-d.z,d.x)*.28)*min(delta*.68,19700.);
        let p=eye+t*d+vec3f(shift.x,(t*t-far_air*far_air)/12742000.,shift.y);
        let h=(p.y-base)/thickness;
        if(h<0. || h>1.){continue;}
        let mass=cloud_lod(p,h,t);
        if(mass<=0.){continue;}
        let light=illumination(p);
        let lit=cloud_light(h,light,dot(light,vec2f(.78,.22)),forward,mu);
        let source=mix(haze,lit*(.68+.34*smoothstep(.12,.58,h)),exp(-delta*.000022));
        let trans=exp(-cloud_extinction*step*mass);
        result=vec4f(result.rgb+result.a*(1.-trans)*source,result.a*trans);
    }
    let blend=smoothstep(0.,2000.,top)*(1.-smoothstep(39000.,72000.,start));
    return mix(vec4f(0,0,0,1),result,blend);
}

// Each frame marches one ray in every 2 x 2 block. The rest reproject the
// previous volume, so the visible grid has four times as many rays.
@compute @workgroup_size(8,8)
fn integrate_sky(@builtin(global_invocation_id) id:vec3u) {
    let cell=id.xy*2u+vec2u(f.sweep);
    if(all(cell<vec2u(f.cloud_size))){march_sky(cell);}
}

@compute @workgroup_size(8,8)
fn reproject_sky(@builtin(global_invocation_id) id:vec3u) {
    if(any(id.xy>=vec2u(f.cloud_size)) || all(id.xy%2u==vec2u(f.sweep))){return;}
    let size=vec3f(textureDimensions(air_out));
    let clip=(vec2f(id.xy)+.5)/f.cloud_size*vec2f(2.,-2.)+vec2f(-1.,1.);
    let d=normalize(f.look.xyz+clip.x*f.right.xyz+clip.y*f.up.xyz);
    let origin=f.previous_world[3];
    let along=f.previous_world*vec4f(d,0.);
    let near=origin+along*(far_air/((size.z-1.)*(size.z-1.)));
    let far=origin+along*far_air;
    let bounds=max(abs(near.xy)/max(.001,near.w),abs(far.xy)/max(.001,far.w));
    if(f.temporal.x==0. || min(near.w,far.w)<=0. || max(bounds.x,bounds.y)>1.){
        march_sky(id.xy);
        return;
    }
    textureStore(air_out,vec3u(id.xy,0u),vec4f(0,0,0,1));
    let old_size=f.previous_cloud_width*vec2f(1.,.5625);
    for(var i=1u;i<u32(size.z);i++){
        let u=f32(i)/(size.z-1.);
        let point=origin+along*(far_air*u*u);
        let uv=.5+vec2f(.5,-.5)*point.xy/point.w;
        let xy=clamp(uv*old_size,vec2f(.5),old_size-.5)/size.xy;
        let old=textureSampleLevel(air_history,linear_repeat,vec3f(xy,(f32(i)+.5)/size.z),0.);
        textureStore(air_out,vec3u(id.xy,i),old);
    }
}

fn march_sky(id:vec2u) {
    let size=textureDimensions(air_out);
    let uv=(vec2f(id)+.5)/f.cloud_size;
    let clip=uv*vec2f(2.,-2.)+vec2f(-1.,1.);
    let d=normalize(f.look.xyz+clip.x*f.right.xyz+clip.y*f.up.xyz);
    let eye=moving(f.eye.xyz);
    let mu=dot(d,f.key.xyz);
    let forward=.80*phase(mu,.62)+.2*phase(mu,-.22);
    let haze_light=vec3f(.148,.285,.54)*f.ambient.rgb;
    let beam=warm*f.light.rgb*(.095+.085*phase(mu,.63));
    let above=smoothstep(base+thickness,base+thickness+2000.,eye.y);
    let jitter=fract(52.982*fract(dot(vec2f(id),vec2f(.06711056,.00583715))));
    var result=vec4f(0,0,0,1);
    var near=0.;
    textureStore(air_out,vec3u(id,0u),result);
    for(var i=1u;i<size.z;i++){
        let u=f32(i)/f32(size.z-1u);
        let far=far_air*u*u;
        let clear=eye.y+min(near*d.y,far*d.y)>base+thickness;
        let below=eye.y+max(near*d.y,far*d.y)<base;
        let spacing=select(26.+.006*near,58.+.009*near,below);
        let count=select(clamp(ceil((far-near)/spacing),2.,24.),1.,clear);
        let step=(far-near)/count;
        for(var j=0.;j<count;j+=1.){
            if(result.a<.007){break;}
            let t=near+(j+.29+.42*fract(jitter+.618034*j))*step;
            let p=eye+t*d;
            if(p.y < -40.){break;}
            let h=(p.y-base)/thickness;
            var mass=0.;
            if(h>0. && h<1.){mass=cloud_lod(p,h,t)*(1.-(1.-above)*smoothstep(12500.,far_air,t));}
            var fog=0.;
            if(p.y<850.){fog=fog_lod(p,t)*(1.-smoothstep(580.,850.,p.y));}
            // Rain hangs as a grey veil below the clouds.
            let veil=f.sky.y*.00021*(1.-smoothstep(0.,.45,h));
            let haze=.000048*exp(-max(0.,p.y)*.00055)+veil;
            var source=(haze*haze_light+veil*vec3f(.24,.17,-.05)*f.ambient.rgb)*mix(vec3f(1.),vec3f(.37,.335,.30),gloom(p.y));
            let extinction=haze+fog+cloud_extinction*mass;
            var visibility=1.;
            if(fog+mass>0. || p.y<base+thickness){
                let light=illumination(p);
                let ground=terrain_light(f.eye.xyz+t*d);
                let sunlit=ground*(.78*light.x+.22*light.y);
                visibility=sunlit;
                let fog_light=vec3f(.125,.214,.318)*f.ambient.rgb*mix(1.,.36,gloom(p.y))+warm*f.light.rgb*sunlit*(.52+.116*forward);
                let lit=cloud_light(h,light,sunlit,forward,mu);
                source+=fog*fog_light+cloud_extinction*mass*lit;
            }
            source+=haze*beam*visibility;
            let trans=exp(-extinction*step);
            result=vec4f(result.rgb+result.a*(1.-trans)*source/extinction,result.a*trans);
        }
        if(i==size.z-1u && result.a>.009 && above>0.){
            let far_volume=distant_clouds(eye,d,mu,forward,jitter);
            result=vec4f(result.rgb+result.a*far_volume.rgb,result.a*far_volume.a);
        }
        textureStore(air_out,vec3u(id,i),result);
        near=far;
    }
}

fn medium(uv:vec2f,distance_m:f32)->vec4f {
    let size=vec3f(textureDimensions(air));
    let xy=clamp(uv*f.cloud_size,vec2f(.5),f.cloud_size-.5)/size.xy;
    let scaled=saturate(distance_m/far_air)*(size.z-1.)*(size.z-1.);
    let i=floor(sqrt(scaled));
    let z=i+(scaled-i*i)/(2.*i+1.);
    return textureSampleLevel(air,linear_repeat,vec3f(xy,(z+.5)/size.z),0.);
}

fn composite(color:vec3f,uv:vec2f,dist:f32)->vec3f {
    let volume=medium(uv,dist);
    return volume.rgb+volume.a*color+(1.-volume.a)*sheet_lightning(uv)+headlight_beam(uv,dist);
}

// Lightning lights the cloud and rain around it. Adding it here, instead of in
// the marched volume, keeps the flash sharp in time.
fn sheet_lightning(uv:vec2f)->vec3f{
    if(f.storm.x<=0.){return vec3f(0.);}
    let clip=uv*vec2f(2.,-2.)+vec2f(-1.,1.);
    let d=normalize(f.look.xyz+clip.x*f.right.xyz+clip.y*f.up.xyz);
    let source=f.bolt.xyz+vec3f(0.,250.,0.)-f.eye.xyz;
    let near=1.-dot(d,normalize(source));
    return vec3f(.75,.86,1.2)*f.storm.x*(1.-.3*f.light.w)*(.26+1.5*exp(-9.*near)+2.2*exp(-90.*near));
}
