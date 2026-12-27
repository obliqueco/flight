@group(0) @binding(7) var noise_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(8) var shapes: texture_3d<f32>;
@group(0) @binding(9) var light_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(10) var sunlight: texture_3d<f32>;
@group(0) @binding(11) var air_out: texture_storage_3d<rgba16float,write>;
@group(0) @binding(12) var air: texture_3d<f32>;
@group(0) @binding(27) var air_history: texture_3d<f32>;
@group(0) @binding(39) var<storage,read> drop_phase: array<vec4f>;
@group(0) @binding(40) var rain_map: texture_2d<f32>;

const period = 16384.;
const weather_span = 5.*period;
const noise_span = .5*weather_span;
const base = 670.;
const thickness = 2010.;
const column_height = 7040.;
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

fn cloud_coords(p:vec3f)->vec3f {
    return p/noise_span+vec3f(f.bolt.w,0.,f.fallen.w);
}

fn rain_cover(p:vec2f)->vec2f {
    return textureSampleLevel(rain_map,linear_repeat,p/weather_span,0.).rg;
}

fn rain_field(p:vec2f)->f32 {
    let rain=smoothstep(vec2f(.3),vec2f(.76),rain_cover(p));
    return mix(rain.x,rain.y,f.front.x);
}

fn low_cloud(p:vec3f,h:f32,dist:f32)->f32 {
    let uvw=cloud_coords(p)+vec3f(.36,.53,.71);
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
    let cover=rain_cover(p.xz);
    let cloud=smoothstep(vec2f(.06),vec2f(.42),cover);
    let showers=smoothstep(0.,.5,f.front.y);
    let breaks=showers*(1.-cloud.x);
    let bank=mix(cloud.x,cloud.y,f.front.x)*showers;
    let floor_h=.15-.08*bank+.07*(form.g-.5);
    let ceiling=max(.38+.21*bank,.45+.15*bank+.26*(large.r-.5)+.21*(form.g-.5));
    let depth=smoothstep(floor_h,floor_h+.14,h)*(1.-smoothstep(.28,ceiling,h));
    let base_mass=.6*bank*depth;
    let edge=shaped-.534+.417*f.sky.x*(1.-breaks)-.063*f.front.x-.225*(1.-profile);
    let coverage=smoothstep(-.052,.05,edge);
    if(coverage==0. || profile==0.){return base_mass;}
    let fine=textureSampleLevel(shapes,linear_repeat,q*vec3f(13.,15.,17.)+.035*form.brg,0.);
    var erosion=.145*(fine.r-.5)+.085*(fine.g-.52);
    let detail=1.-smoothstep(2600.,20600.,dist);
    if(detail>0.){
        let wisp=textureSampleLevel(shapes,linear_repeat,uvw*vec3f(25.,42.,37.)+fine.rbg*.062,0.);
        erosion+=detail*(.14*(wisp.b-.5)+.095*(wisp.g-.5));
    }
    let density=smoothstep(-.008,.103,edge+erosion);
    return max(base_mass,density*profile*coverage*(1.-breaks*saturate(1.3*f.sky.x)));
}

fn turret(q:vec2f,h:f32,width:f32,top:f32)->f32 {
    let cap=max(0.,(h-top)*1.85+width);
    return width-length(vec3f(q,cap));
}

fn cumulonimbus(p:vec3f,dist:f32)->f32 {
    var nearest=9.;
    var local=vec2f(0.);
    var cell=f.cells[0];
    for(var i=0;i<3;i++){
        let bounds=f.cells[i].bounds;
        let delta=p.xz-bounds.xy;
        let q=(delta-round(delta/weather_span)*weather_span)/bounds.z;
        let r=dot(q,q);
        if(r<nearest){
            nearest=r;
            local=q;
            cell=f.cells[i];
        }
    }
    let h=(p.y-base)/(cell.bounds.w-base);
    let floor_rise=.07*nearest;
    if(nearest>=9. || h>1.18 || h<floor_rise-.05){return 0.;}
    let axis=cell.profile.xy;
    let maturity=cell.profile.w;
    let aspect=cell.profile.z;
    let along=vec2f(dot(local,axis),dot(local,vec2f(-axis.y,axis.x)));
    let uv=cloud_coords(p);
    let tower=textureSampleLevel(shapes,linear_repeat,uv*vec3f(4.,3.,4.)+.27,0.);
    let lean=h*vec2f(.13+.36*maturity,.26*axis.x);
    let q=(along-lean+.34*(tower.rb-.5))/vec2f(1.,aspect);
    let foot=1.-smoothstep(.08,.49,h);
    let spread=.55+.46*(1.-aspect);
    let main=turret(q+vec2f(.11,.02),h,.46+.24*foot,1.07);
    let flank=turret(q-vec2f(spread,.14),h,.31+.21*foot,.46+.38*(1.-maturity));
    let rear=turret(q+vec2f(spread,-.21),h,.33+.21*foot,.69+.19*axis.y);
    let bud=turret(q+vec2f(.32,.49),h,.31+.11*foot,.59+.21*axis.x);
    let towers=max(max(main,bud),max(flank,rear));
    let blown=q-vec2f(.69*maturity,-.1);
    let anvil=length(blown/vec2f(.8+1.03*maturity,.62+.47*maturity));
    let lid=.96+.06*(tower.r-.5)-.05*anvil;
    let ice=min(.56*(1.-anvil),min(lid-h,h-lid+.28-.22*anvil)*4.);
    let shape=max(towers,ice-1.12*(1.-maturity)*(1.-maturity));
    if(shape<-.48){return 0.;}
    let lobes=textureSampleLevel(shapes,linear_repeat,uv*vec3f(8.,7.,8.)+.036*tower.gbr,0.);
    let curl=textureSampleLevel(shapes,linear_repeat,uv*vec3f(19.,17.,19.)+.045*lobes.rgb,0.);
    let billows=.57*(tower.g-.43)+.46*(lobes.g-.43)+.28*(lobes.r-.5)+.27*(curl.g-.46);
    let floor_h=.041+.092*(lobes.r-.5)+.061*(curl.g-.4)+floor_rise;
    let outline=min(shape+billows*(1.-.55*maturity*smoothstep(.68,.89,h)),(h-floor_h)*4.);
    if(outline<-.08){return 0.;}
    let detail=textureSampleLevel(shapes,linear_repeat,uv*vec3f(41.,37.,41.)+.037*curl.brg,0.);
    let erosion=(detail.g+.55*detail.b-.735)*mix(.17,.09,smoothstep(3000.,16000.,dist));
    return smoothstep(-.036,.16,outline+erosion)*(.65+.35*lobes.r);
}

fn cloud_density(p:vec3f,h:f32,dist:f32)->f32 {
    var mass=0.;
    if(h<1.){mass=low_cloud(p,h,dist);}
    if(f.front.x>0. && p.y<7450.){
        mass=max(mass,cumulonimbus(p,dist)*f.front.x*f.front.x);
    }
    let uv=cloud_coords(p);
    if(mass<.28 && p.y>2750. && p.y<3850.){
        let layer=textureSampleLevel(shapes,linear_repeat,uv*vec3f(3.,9.,3.),0.);
        let tufts=textureSampleLevel(shapes,linear_repeat,uv*vec3f(13.,25.,15.)+layer.rbg*.047,0.);
        let profile=1.-abs(p.y-3300.+360.*(layer.g-.5))/550.;
        let cover=layer.r+.36*(tufts.g-.5)+.12*f.sky.x-.22*(1.-profile)-.085*f.front.x;
        mass=max(mass,.28*profile*smoothstep(.65,.81,cover));
    }
    if(mass<.024 && p.y>6250.){
        let high=textureSampleLevel(shapes,linear_repeat,uv*vec3f(2.,4.,3.)+.43,0.);
        let strands=vec3f(2.*uv.x+uv.z,24.*uv.y,39.*uv.z-13.*uv.x);
        let wisp=textureSampleLevel(shapes,linear_repeat,strands+.14*high.agr,0.);
        let profile=saturate(1.-abs(p.y-6950.+500.*(high.g-.5))/620.);
        let streak=high.r+.69*(wisp.r-.5)-.11*f.front.x;
        mass=max(mass,(.024-.013*f.front.x)*profile*smoothstep(.52,.82,streak));
    }
    return mass;
}

fn layer_height(u:f32)->f32 {
    return column_height*u*(.32+.68*u);
}

fn layer_uv(y:f32)->f32 {
    let inset=.5/f32(textureDimensions(sunlight).z);
    let h=saturate((y-base)/column_height);
    return clamp((sqrt(.1024+2.72*h)-.32)/1.36,inset,1.-inset);
}

fn cloud_lod(p:vec3f,h:f32,dist:f32)->f32 {
    if(dist<=4000.){return cloud_density(p,h,dist);}
    let uvw=vec3f(p.xz/weather_span,layer_uv(p.y));
    var mass=textureSampleLevel(sunlight,linear_repeat,uvw,0.).b;
    if(mass>0. && mass<.85 && dist<19500.){
        let detail=textureSampleLevel(shapes,linear_repeat,p*(23./noise_span),0.);
        let curl=textureSampleLevel(shapes,linear_repeat,p*(51./noise_span)+detail.grb*.037,0.);
        let erosion=.6*(detail.g-.5)+.3*(detail.r-.5)+.4*(curl.g-.51);
        let displaced=p+270.*(detail.rbg-.5)+110.*(curl.brg-.5);
        mass=mix(mass,cached_density(displaced),.72)*mix(.04,1.35,smoothstep(-.04,.3,mass+erosion));
    }
    if(dist>=5600.){return mass;}
    return mix(cloud_density(p,h,dist),mass,smoothstep(4000.,5600.,dist));
}

@compute @workgroup_size(8,8)
fn sunlight_volume(@builtin(global_invocation_id) invocation:vec3u) {
    let id=invocation+vec3u(0u,8u*u32(f.sky.w),0u);
    let size=textureDimensions(light_out);
    let ground=(vec2f(id.xy)+.5)*weather_span/vec2f(size.xy);
    var depth=0.;
    for(var i=i32(size.z)-1;i>=0;i--){
        var delta=0.;
        let low=layer_height(f32(i)/f32(size.z));
        let high=layer_height(f32(i+1)/f32(size.z));
        let dz=(high-low)/3.;
        for(var j=0;j<3;j++){
            let y=base+low+(f32(j)+.5)*dz;
            let p=vec3f(ground.x,0.,ground.y)+f.key.xyz*(y/f.key.y);
            delta+=cloud_density(p,(y-base)/thickness,0.)*cloud_extinction*dz/f.key.y;
        }
        let t=depth+.5*delta;
        let h=(f32(i)+.5)/f32(size.z);
        let point=vec3f(ground.x,base+layer_height(h),ground.y);
        let mass=cloud_density(point,(point.y-base)/thickness,11000.);
        let fog=sea_fog(vec3f(ground.x,850.*h,ground.y));
        textureStore(light_out,vec3i(vec2i(id.xy),i),vec4f(exp(-t),exp(-.18*t),mass,sqrt(fog*700.)));
        depth+=delta;
    }
}

fn illumination(p:vec3f)->vec2f {
    let uv=(p.xz-f.key.xz*(p.y/f.key.y))/weather_span;
    return textureSampleLevel(sunlight,linear_repeat,vec3f(uv,layer_uv(p.y)),0.).rg;
}

fn terrain_light(p:vec3f)->f32 {
    if(p.y>=2040.){return 1.;}
    let fade=tile_fade(p.xz);
    if(fade>=1.){return 1.;}
    let height=textureSampleLevel(relief,linear_repeat,p.xz/period+.50048828125,0.).g*2040.;
    if(p.y>=height){return 1.;}
    let shadow=height-subsidence(p.xz);
    return mix(smoothstep(-24.,0.,p.y-shadow),1.,fade);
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

fn rainbow(d:vec3f)->vec3f {
    if(f.front.y<=0. || f.solar.y<=0.){return vec3f(0.);}
    let radius=acos(clamp(dot(d,-f.solar.xyz),-1.,1.));
    let bins=arrayLength(&drop_phase);
    let x=clamp(radius*(f32(bins)/3.14159265)-.5,0.,f32(bins-1u));
    let i=min(u32(x),bins-2u);
    let spectrum=mix(drop_phase[i].rgb,drop_phase[i+1u].rgb,x-f32(i));
    return .5*f.light.rgb*smoothstep(0.,.035,f.solar.y)*spectrum;
}

fn sea_fog(p:vec3f)->f32 {
    let banks=textureSampleLevel(shapes,linear_repeat,p*vec3f(2.,7.,2.)/period+.32,0.);
    let streak=textureSampleLevel(shapes,linear_repeat,p*vec3f(6.,15.,6.)/period,0.);
    let coverage=smoothstep(.39,.71,banks.r+.32*(streak.r-.5));
    return (.000042+.00074*coverage)*exp(-max(p.y,0.)/(68.+124.*coverage));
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

fn cached_density(p:vec3f)->f32 {
    return textureSampleLevel(sunlight,linear_repeat,vec3f(p.xz/weather_span,layer_uv(p.y)),0.).b;
}

fn cloud_light(p:vec3f,h:f32,light:vec2f,sunlit:f32,forward:f32,mu:f32)->vec3f {
    let dull=max(f.sky.x*f.sky.x,f.front.x)*(1.-smoothstep(.08,.91,h));
    let billow=textureSampleLevel(shapes,linear_repeat,p*(21./noise_span),0.);
    let detail=textureSampleLevel(shapes,linear_repeat,p*(54./noise_span)+billow.bgr*.043,0.);
    let relief_p=p+410.*(billow.gbr-.5)+188.*(detail.grb-.5);
    let shadow=cached_density(relief_p+vec3f(0.,275.,0.));
    let deep_shadow=cached_density(relief_p+vec3f(0.,730.,0.));
    let side=cached_density(relief_p+f.key.xyz*290.);
    let texture=.35*(billow.g-.45)+.23*(detail.g-.45)+.15*(detail.b-.5);
    let open=saturate(.93-.56*shadow-.34*deep_shadow-.41*side+texture);
    let height=saturate(h*.43);
    let scatter=mix(vec3f(.029,.049,.081),vec3f(.162,.225,.319),height);
    let ambient=scatter+mix(vec3f(.124,.15,.185),vec3f(.36,.39,.435),height)*open;
    let silver=.098*light.y*forward+.015*phase(mu,.83)*light.x;
    let bounce=.25*light.y*(1.-light.x)+.16*open*open*(1.-side);
    let deep=1.-.3*dull;
    let relief_light=mix(1.,.68+.29*open+.4*texture,f.front.x*smoothstep(.42,1.3,h));
    return relief_light*(ambient*f.ambient.rgb*mix(1.,deep,.7)+deep*vec3f(1.,.875,.698)*f.light.rgb*((1.02+.36*open)*sunlit+silver+bounce));
}

fn distant_clouds(eye:vec3f,d:vec3f,mu:f32,forward:f32,jitter:f32)->vec4f {
    let above=smoothstep(3300.,9700.,eye.y);
    let reach=mix(34500.,78000.,above);
    let slope=select(d.y,.00001,abs(d.y)<.00001);
    let ends=(vec2f(base-490.,base+column_height)-eye.y)/slope;
    let start=max(far_air,min(ends.x,ends.y));
    let stop=min(reach,max(ends.x,ends.y));
    var result=vec4f(0,0,0,1);
    if(stop<=start){return result;}
    let count=clamp(ceil((stop-start)/mix(440.,215.,above)),4.,80.);
    let step=(stop-start)/count;
    let haze=mix(vec3f(.23,.4,.63)*f.ambient.rgb,vec3f(.85,.705,.56)*f.light.rgb,pow(saturate(mu),4.));
    for(var i=0.;i<count;i+=1.){
        if(result.a<.009){break;}
        let t=start+(i+.29+.42*fract(jitter+.618034*i))*step;
        let delta=t-far_air;
        var shift=vec2f(0.);
        if(t>33000.){
            let warp=textureSampleLevel(shapes,linear_repeat,vec3f(d.xz*t*.000009,.63),0.).ra-.5;
            shift=(warp-vec2f(-d.z,d.x)*.28)*min((t-33000.)*.68,19700.)*(1.-.65*f.front.x);
        }
        let p=eye+t*d+vec3f(shift.x,(t*t-far_air*far_air)/12742000.,shift.y);
        let h=(p.y-base)/thickness;
        if(h<0. || p.y>base+column_height){continue;}
        var mass=cached_density(p);
        if(mass<=0.){continue;}
        if(f.front.x>0. && h>.8){
            let edge=textureSampleLevel(shapes,linear_repeat,p*(11./noise_span),0.);
            let billow=cached_density(p+470.*(edge.rgb-.5));
            let limit=1.-smoothstep(41000.,57000.,t);
            mass=mix(mass,(.31*mass+.69*billow)*limit,f.front.x);
        }
        mass*=pow(1.-smoothstep(.58*reach,reach,t),3.);
        let light=illumination(p);
        let lit=cloud_light(p,h,light,dot(light,vec2f(.78,.22)),forward,mu);
        let source=mix(haze,lit,exp(-delta*mix(.00016,.000022,above)));
        let trans=exp(-cloud_extinction*step*mass);
        result=vec4f(result.rgb+result.a*(1.-trans)*source,result.a*trans);
    }
    return result;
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
    let bow=rainbow(d);
    let jitter=fract(52.982*fract(dot(vec2f(id),vec2f(.06711056,.00583715))));
    var result=vec4f(0,0,0,1);
    var near=0.;
    textureStore(air_out,vec3u(id,0u),result);
    for(var i=1u;i<size.z;i++){
        let u=f32(i)/f32(size.z-1u);
        let far=far_air*u*u;
        let clear=eye.y+min(near*d.y,far*d.y)>base+column_height;
        let below=eye.y+max(near*d.y,far*d.y)<base;
        let high=eye.y+min(near*d.y,far*d.y)>base+thickness;
        let spacing=select(29.+.006*near,62.+.009*near,below||high);
        let count=select(clamp(ceil((far-near)/spacing),2.,24.),1.,clear);
        let step=(far-near)/count;
        for(var j=0.;j<count;j+=1.){
            if(result.a<.007){break;}
            let t=near+(j+.29+.42*fract(jitter+.618034*j))*step;
            let p=eye+t*d;
            if(p.y < -40.){break;}
            let h=(p.y-base)/thickness;
            var mass=0.;
            if(h>0. && p.y<base+column_height){mass=cloud_lod(p,h,t);}
            var fog=0.;
            if(p.y<850.){fog=fog_lod(p,t)*(1.-smoothstep(580.,850.,p.y));}
            var rain=0.;
            var veil=0.;
            if(h<.5 && f.front.y>0.){
                let field=rain_field(p.xz);
                if(field>0.){
                    let fall=p.xz+f.front.zw*(p.y/42.);
                    let bands=textureSampleLevel(shapes,linear_repeat,vec3f(fall.x,p.y*.11,fall.y)*vec3f(19.,8.,9.)/noise_span,0.);
                    let shaft=smoothstep(.28,.71,bands.r+.32*(bands.g-.48));
                    rain=field*f.front.y*(.00036+.00053*f.front.x)*(.48+1.1*shaft);
                    veil=rain*(1.-smoothstep(0.,.5,h));
                }
            }
            let haze=.000048*exp(-max(0.,p.y)*.00055)+veil;
            let shade=max(f.sky.x*f.sky.x*under_cloud(p.y),saturate(veil*3200.));
            var source=(haze*haze_light+veil*vec3f(.17,.11,-.04)*f.ambient.rgb)*mix(vec3f(1.),vec3f(.34,.33,.32),shade);
            let extinction=haze+fog+cloud_extinction*mass;
            var visibility=1.;
            if(fog+mass>0. || p.y<base+thickness){
                let light=illumination(p);
                let ground=terrain_light(f.eye.xyz+t*d);
                let sunlit=ground*(.78*light.x+.22*light.y);
                visibility=sunlit;
                if(veil>0. && light.x>0. && f.solar.y>0.){
                    let depth=1.-saturate(2.*h);
                    let column=max(0.,base-p.y)+.5*thickness*depth*depth*depth*(1.-.5*depth);
                    let direct=ground*light.x*exp(-rain*column/f.solar.y);
                    source+=veil*direct*bow;
                }
                let fog_light=vec3f(.125,.214,.318)*f.ambient.rgb*mix(1.,.36,shade)+warm*f.light.rgb*sunlit*(.52+.116*forward);
                source+=fog*fog_light;
                if(mass>0.){
                    source+=cloud_extinction*mass*cloud_light(p,h,light,sunlit,forward,mu);
                }
            }
            source+=haze*beam*visibility*(1.-.88*shade);
            let trans=exp(-extinction*step);
            result=vec4f(result.rgb+result.a*(1.-trans)*source/extinction,result.a*trans);
        }
        if(i==size.z-1u && result.a>.009){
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
    return vec3f(.75,.86,1.2)*f.storm.x*(1.-.3*f.light.w)*(.045*f.sky.y+1.5*exp(-24.*near)+2.2*exp(-140.*near));
}
