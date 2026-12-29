@group(0) @binding(7) var noise_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(8) var shapes: texture_3d<f32>;
@group(0) @binding(9) var light_out: texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(10) var sunlight: texture_3d<f32>;
@group(0) @binding(11) var air_out: texture_storage_3d<rgba16float,write>;
@group(0) @binding(12) var air: texture_3d<f32>;
@group(0) @binding(27) var air_history: texture_3d<f32>;
@group(0) @binding(39) var<storage,read> drop_phase: array<vec4f>;
@group(0) @binding(40) var rain_map: texture_2d<f32>;
@group(0) @binding(44) var<storage,read_write> cloud_strips:array<vec2u>;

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
    return mix(rain.x,rain.y,saturate(f.front.x/max(f.front.y,.0001)));
}

fn overturn(eddy:vec2f)->vec3f {
    let across=dot(eddy,f.flow.zw);
    let lift=dot(eddy,vec2f(-f.flow.w,f.flow.z));
    return vec3f(-f.flow.y*across,lift,f.flow.x*across);
}

fn low_cloud(p:vec3f,h:f32,dist:f32)->f32 {
    let uvw=cloud_coords(p)+vec3f(.36,.53,.71);
    let front=textureSampleLevel(shapes,linear_repeat,vec3f(uvw.x,.37,uvw.z),0.);
    let cover=rain_cover(p.xz);
    let showers=smoothstep(0.,.5,f.front.y-f.front.x);
    let banks=smoothstep(vec2f(.06),vec2f(.42),cover);
    let breaks=showers*(1.-banks.x);
    let bank=max(banks.x*showers,banks.y*f.front.x);
    let humidity=.55*(cover.x-.5)+.45*(front.a-.5);
    let sheet=smoothstep(.31,.83,f.sky.x+.68*humidity)*(1.-breaks);
    let convection=(1.-.82*sheet)*smoothstep(.04,.51,h);
    let lean=vec3f(f.front.z,0.,f.front.w)*(h*24./noise_span);
    let wind=uvw-lean;
    let warp=(front.rbg-.5)*vec3f(.11,.043,.075);
    let street=vec3f(4.*wind.x-wind.z,2.*wind.y,wind.x+2.*wind.z);
    let large=textureSampleLevel(shapes,linear_repeat,street+warp,0.);
    let roll=overturn(large.gb-.5)*vec3f(.016,.009,.016);
    let q=wind+(large.gbr-.5)*vec3f(.019,.009,.016)+roll*convection;
    let form=textureSampleLevel(shapes,linear_repeat,q*vec3f(7.,5.5,9.),0.);
    let shaped=.51*large.r+.19*form.r+.2*form.g+.1*front.r+.23*(front.a-.5);
    let bottom=.115-.067*bank+.065*(front.g-.5)+.044*(large.b-.5)+.035*bank*(form.g-.5);
    let domes=.59+.35*(large.g-.5)+.39*(form.g-.5)+.32*(large.a-.5)+.45*(front.g-.5);
    let lid=.46+.3*bank+.26*(large.r-.5)+.2*(form.g-.5)+.12*(front.g-.5);
    let top=clamp(mix(domes,lid,sheet),.27,.99);
    let profile=smoothstep(bottom,bottom+.084,h)*(1.-smoothstep(.46*top,top,h));
    let depth=smoothstep(bottom,bottom+.12,h)*(1.-smoothstep(.22,max(.27,lid),h));
    let base_mass=max(.56*bank,.18*sheet*sheet)*depth;
    let edge=shaped-.563+(.29+.26*humidity)*f.sky.x*(1.-breaks)-.045*f.front.x-.225*(1.-profile);
    let coverage=smoothstep(-.073,.065,edge);
    if(coverage==0. || profile==0.){return base_mass;}
    let curl=overturn(form.bg-.5)*(.002+.005*convection);
    let fine=textureSampleLevel(shapes,linear_repeat,(q+curl)*vec3f(13.,15.,17.)+.035*form.brg,0.);
    var erosion=.145*(fine.r-.5)+.085*(fine.g-.52);
    let detail=1.-smoothstep(2600.,20600.,dist);
    if(detail>0.){
        let wisp=textureSampleLevel(shapes,linear_repeat,(wind+curl)*vec3f(25.,42.,37.)+fine.rbg*.062-vec3f(0.,f.advection.z,0.),0.);
        erosion+=detail*(.14*(wisp.b-.5)+.095*(wisp.g-.5));
    }
    let density=smoothstep(-.008,.103,edge+erosion);
    return max(base_mass,density*profile*coverage*(1.-breaks));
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
    let growth=smoothstep(.62*h,.29+.65*h,f.front.x);
    if(growth==0.){return 0.;}
    let axis=cell.profile.xy;
    let maturity=cell.profile.w*smoothstep(.36,.97,f.front.x);
    let aspect=cell.profile.z;
    let along=vec2f(dot(local,axis),dot(local,vec2f(-axis.y,axis.x)));
    let downwind=f.flow.xy-.21*vec2f(-f.flow.y,f.flow.x);
    let cross=vec2f(-axis.y,axis.x);
    let shear=vec2f(dot(downwind,axis),dot(downwind,cross));
    let uv=cloud_coords(p)-vec3f(downwind.x,0.,downwind.y)*(.024*h);
    let tower=textureSampleLevel(shapes,linear_repeat,uv*vec3f(4.,3.,4.)+.27,0.);
    let lean=h*shear*(.12+.28*maturity);
    let q=(along-lean+.34*(tower.rb-.5))/vec2f(1.,aspect);
    let foot=1.-smoothstep(.08,.49,h);
    let spread=.55+.46*(1.-aspect);
    let rise=smoothstep(.02,.86,f.front.x);
    let trailing=smoothstep(.19,.95,f.front.x);
    let main=turret(q+vec2f(.11,.02),h,.46+.24*foot,1.07*rise);
    let flank=turret(q-vec2f(spread,.14),h,.31+.21*foot,(.84-.38*maturity)*trailing);
    let rear=turret(q+vec2f(spread,-.21),h,.33+.21*foot,(.69+.19*axis.y)*rise);
    let bud=turret(q+vec2f(.32,.49),h,.31+.11*foot,(.59+.21*axis.x)*trailing);
    let towers=max(max(main,bud),max(flank,rear));
    let blown=along-lean+.2*(tower.rb-.5)-shear*(.71*maturity);
    let fan=vec2f(dot(blown,shear),dot(blown,vec2f(-shear.y,shear.x)));
    let anvil=length(fan/vec2f(.77+1.05*maturity,.56+.47*maturity));
    let lid=.96+.06*(tower.r-.5)-.05*anvil;
    let ice=min(.56*(1.-anvil),min(lid-h,h-lid+.28-.22*anvil)*4.);
    let shape=max(towers,ice-1.12*(1.-maturity)*(1.-maturity));
    if(shape<-.48){return 0.;}
    let lift=vec3f(0.,f.advection.z,0.);
    let plume=uv+.018*overturn(tower.gb-.5)*smoothstep(.05,.63,h);
    let lobes=textureSampleLevel(shapes,linear_repeat,plume*vec3f(8.,7.,8.)+.036*tower.gbr,0.);
    let curl=textureSampleLevel(shapes,linear_repeat,plume*vec3f(19.,17.,19.)+.045*lobes.rgb-lift,0.);
    let billows=.57*(tower.g-.43)+.46*(lobes.g-.43)+.28*(lobes.r-.5)+.27*(curl.g-.46);
    let floor_h=.041+.092*(lobes.r-.5)+.061*(curl.g-.4)+floor_rise;
    let outline=min(shape+billows*(1.-.55*maturity*smoothstep(.68,.89,h)),(h-floor_h)*4.);
    if(outline<-.08){return 0.;}
    let detail=textureSampleLevel(shapes,linear_repeat,plume*vec3f(41.,37.,41.)+.037*curl.brg-2.*lift,0.);
    let erosion=(detail.g+.55*detail.b-.735)*mix(.17,.09,smoothstep(3000.,16000.,dist));
    return growth*smoothstep(-.036,.16,outline+erosion)*(.65+.35*lobes.r);
}

fn cloud_density(p:vec3f,h:f32,dist:f32)->f32 {
    var mass=0.;
    if(h<1.){mass=low_cloud(p,h,dist);}
    if(f.front.x>0. && p.y<min(7450.,base+10000.*f.front.x)){
        mass=max(mass,cumulonimbus(p,dist)*f.front.x);
    }
    let drift=vec3f(f.shear.x,0.,f.shear.y)/noise_span;
    if(mass<.28 && p.y>2650. && p.y<3950.){
        let uv=cloud_coords(p)-drift;
        let layer=textureSampleLevel(shapes,linear_repeat,uv*vec3f(3.,9.,3.),0.);
        let tufts=textureSampleLevel(shapes,linear_repeat,uv*vec3f(15.,21.,11.)+layer.rbg*.042,0.);
        let sheet=smoothstep(.27,.83,f.sky.x+.62*(layer.a-.5));
        let profile=1.-smoothstep(30.,460.+100.*sheet,abs(p.y-3300.+170.*(layer.g-.5)));
        let cover=layer.r+mix(.48,.13,sheet)*(tufts.g-.5)+.19*sheet-.16*(1.-profile)-.085*f.front.x;
        mass=max(mass,profile*(.22*smoothstep(.66,.85,cover)+.023*smoothstep(.28,.94,sheet)));
    }
    if(mass<.03 && p.y>6150.){
        let uv=cloud_coords(p)-2.*drift;
        let high=textureSampleLevel(shapes,linear_repeat,uv*vec3f(2.,4.,3.)+.43,0.);
        let strands=vec3f(uv.x+2.*uv.z,16.*uv.y,12.*uv.x-5.*uv.z+6.*uv.y);
        let wisp=textureSampleLevel(shapes,linear_repeat,strands+.14*high.agr,0.);
        let profile=1.-smoothstep(0.,570.,abs(p.y-6950.+340.*(high.g-.5)));
        let veil=smoothstep(.16,.66,f.sky.x+.55*(high.a-.5));
        let streak=high.r+.65*(wisp.r-.5)-.11*f.front.x;
        let flakes=smoothstep(.58,.76,wisp.g)*smoothstep(.54,.78,high.b);
        mass=max(mass,profile*(.006*veil+.02*max(flakes,smoothstep(.53,.81,streak))));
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

fn ridge_flow(p:vec3f,h:f32)->vec3f {
    if(h>=1.){return p;}
    let upwind=p.xz+f.drift-160.*f.flow.xy;
    let ridge=textureSampleLevel(elevation,linear_repeat,upwind/period+.50048828125,0.);
    let height=dot(ridge.rg,vec2f(1.,256.))*(255./16.);
    if(height<200.){return p;}
    let clearance=p.y-height+subsidence(upwind);
    let influence=smoothstep(200.,760.,height)*(1.-smoothstep(100.,970.,clearance));
    let downhill=clamp((ridge.ba*255.-128.)/64.,vec2f(-.8),vec2f(.8));
    let slope=dot(downhill,f.flow.xy);
    let bypass=(downhill-slope*f.flow.xy)*68.;
    let rise=83.-58.*slope;
    return p-influence*(1.-smoothstep(.78,1.,h))*vec3f(bypass.x,rise,bypass.y);
}

fn cloud_lod(p:vec3f,h:f32,dist:f32)->f32 {
    var near=0.;
    if(dist<5600.){
        let parcel=ridge_flow(p,h);
        near=cloud_density(parcel,(parcel.y-base)/thickness,dist);
        if(dist<=4000.){return near;}
    }
    var mass=cached_density(p);
    if(mass>.001 && mass<.92 && dist<17500.){
        let detail=textureSampleLevel(shapes,linear_repeat,p*(23./noise_span),0.);
        let curl=textureSampleLevel(shapes,linear_repeat,p*(51./noise_span)+detail.grb*.037,0.);
        let erosion=.6*(detail.g-.5)+.3*(detail.r-.5)+.4*(curl.g-.51);
        let displaced=p+270.*(detail.rbg-.5)+110.*(curl.brg-.5);
        let weight=smoothstep(.001,.012,mass)*(1.-smoothstep(.72,.92,mass))*(1.-smoothstep(12500.,17500.,dist));
        let billow=mix(mass,cached_density(displaced),.66)*mix(.16,1.24,smoothstep(-.08,.28,mass+erosion));
        mass=mix(mass,billow,weight);
    }
    if(dist>=5600.){return mass;}
    return mix(near,mass,smoothstep(4000.,5600.,dist));
}

fn strip_index(id:vec3u,size:vec3u)->u32 {
    let height=arrayLength(&cloud_strips)/(size.x*size.z);
    return (id.z*height+id.y%height)*size.x+id.x;
}

@compute @workgroup_size(8,8)
fn snapshot_clouds(@builtin(global_invocation_id) invocation:vec3u) {
    let id=invocation+vec3u(0u,8u*u32(f.sky.w),0u);
    let index=strip_index(id,textureDimensions(sunlight));
    cloud_strips[index].x=pack4x8unorm(textureLoad(sunlight,id,0));
}

@compute @workgroup_size(8,8)
fn blend_clouds(@builtin(global_invocation_id) invocation:vec3u,@builtin(num_workgroups) groups:vec3u) {
    let age=invocation.y/8u;
    if((u32(f.shear.w)&(1u<<age))==0u){return;}
    let size=textureDimensions(light_out);
    let y=(size.y+u32(f.shear.z)*8u-age*8u+invocation.y%8u)%size.y;
    let id=vec3u(invocation.x,y,invocation.z);
    let pair=cloud_strips[strip_index(id,size)];
    let t=f32(age+1u)/f32(groups.y);
    textureStore(light_out,id,mix(unpack4x8unorm(pair.x),unpack4x8unorm(pair.y),t));
}

@compute @workgroup_size(8,8)
fn sunlight_volume(@builtin(global_invocation_id) invocation:vec3u,@builtin(num_workgroups) groups:vec3u) {
    let id=invocation+vec3u(0u,8u*u32(f.sky.w),0u);
    let size=textureDimensions(light_out);
    let ground=(vec2f(id.xy)+.5)*weather_span/vec2f(size.xy);
    var depth=0.;
    for(var i=i32(size.z)-1;i>=0;i--){
        var delta=0.;
        let low=layer_height(f32(i)/f32(size.z));
        let high=layer_height(f32(i+1)/f32(size.z));
        let samples=select(2,1,low>thickness);
        let dz=(high-low)/f32(samples);
        for(var j=0;j<samples;j++){
            let y=base+low+(f32(j)+.5)*dz;
            let p=vec3f(ground.x,0.,ground.y)+f.key.xyz*(y/f.key.y);
            delta+=cloud_density(p,(y-base)/thickness,20600.)*cloud_extinction*dz/f.key.y;
        }
        let t=depth+.5*delta;
        let h=(f32(i)+.5)/f32(size.z);
        let point=vec3f(ground.x,base+layer_height(h),ground.y);
        let mass=cloud_density(point,(point.y-base)/thickness,11000.);
        let fog=sea_fog(vec3f(ground.x,850.*h,ground.y));
        let value=vec4f(exp(-t),exp(-.18*t),sqrt(mass),sqrt(fog*700.));
        let voxel=vec3u(id.xy,u32(i));
        if(groups.y==1u){
            cloud_strips[strip_index(voxel,size)].y=pack4x8unorm(value);
        }else{
            textureStore(light_out,voxel,value);
        }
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
    let coverage=smoothstep(.49,.74,banks.r+.46*(streak.r-.5));
    let height=max(p.y,0.);
    let layer=height-48.-60.*(banks.g-.5);
    let ribbon=exp(-layer*layer/1800.);
    return .000015*exp(-height/110.)+.00049*coverage*ribbon;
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
    let root=textureSampleLevel(sunlight,linear_repeat,vec3f(p.xz/weather_span,layer_uv(p.y)),0.).b;
    return root*root;
}

fn scatter_cloud(h:f32,light:vec2f,sunlit:f32,forward:f32,mu:f32,open:f32,side:f32,texture:f32)->vec3f {
    let dull=max(f.sky.x*f.sky.x,f.front.x)*(1.-smoothstep(.08,.91,h));
    let height=saturate(h*.43);
    let scatter=mix(vec3f(.029,.049,.081),vec3f(.162,.225,.319),height);
    let ambient=scatter+mix(vec3f(.124,.15,.185),vec3f(.36,.39,.435),height)*open;
    let silver=.098*light.y*forward+.015*phase(mu,.83)*light.x;
    let bounce=.25*light.y*(1.-light.x)+.16*open*open*(1.-side);
    let deep=1.-.3*dull;
    let relief_light=mix(1.,.68+.29*open+.4*texture,f.front.x*smoothstep(.42,1.3,h));
    return relief_light*(ambient*f.ambient.rgb*mix(1.,deep,.7)+deep*vec3f(1.,.875,.698)*f.light.rgb*((1.02+.36*open)*sunlit+silver+bounce));
}

fn cloud_light(p:vec3f,h:f32,light:vec2f,sunlit:f32,forward:f32,mu:f32,mass:f32,dist:f32)->vec3f {
    let weight=smoothstep(.006,.085,mass)*(1.-smoothstep(11500.,18000.,dist));
    var open=.39+.54*light.y;
    var side=1.-light.y;
    var texture=0.;
    if(weight>0.){
        let billow=textureSampleLevel(shapes,linear_repeat,p*(21./noise_span),0.);
        let detail=textureSampleLevel(shapes,linear_repeat,p*(54./noise_span)+billow.bgr*.043,0.);
        let relief_p=p+410.*(billow.gbr-.5)+188.*(detail.grb-.5);
        let shadow=cached_density(relief_p+vec3f(0.,275.,0.));
        let deep_shadow=cached_density(relief_p+vec3f(0.,730.,0.));
        let flank=cached_density(relief_p+f.key.xyz*290.);
        texture=.35*(billow.g-.45)+.23*(detail.g-.45)+.15*(detail.b-.5);
        open=mix(open,saturate(.93-.56*shadow-.34*deep_shadow-.41*flank+texture),weight);
        side=mix(side,flank,weight);
    }
    return scatter_cloud(h,light,sunlit,forward,mu,open,side,weight*texture);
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
        if(mass<.00025){continue;}
        if(f.front.x>0. && h>.8){
            let edge=textureSampleLevel(shapes,linear_repeat,p*(11./noise_span),0.);
            let billow=cached_density(p+470.*(edge.rgb-.5));
            let limit=1.-smoothstep(41000.,57000.,t);
            let weight=f.front.x*smoothstep(.8,1.1,h)*smoothstep(0.,.045,mass);
            mass=mix(mass,(.31*mass+.69*billow)*limit,weight);
        }
        mass*=pow(1.-smoothstep(.58*reach,reach,t),3.);
        let light=illumination(p);
        let lit=scatter_cloud(h,light,dot(light,vec2f(.78,.22)),forward,mu,.39+.54*light.y,1.-light.y,0.);
        let source=mix(haze,lit,exp(-delta*mix(.00016,.000022,above)));
        let trans=exp(-cloud_extinction*step*mass);
        result=vec4f(result.rgb+result.a*(1.-trans)*source,result.a*trans);
    }
    return result;
}

// Each frame marches one ray per block and reprojects the rest.
@compute @workgroup_size(8,8)
fn integrate_sky(@builtin(global_invocation_id) id:vec3u) {
    let cell=id.xy*vec2u(u32(f.cloud_stride),2u)+vec2u(f.sweep);
    if(all(cell<vec2u(f.cloud_size))){march_sky(cell);}
}

@compute @workgroup_size(8,8)
fn reproject_sky(@builtin(global_invocation_id) id:vec3u) {
    if(any(id.xy>=vec2u(f.cloud_size)) || all(id.xy%vec2u(u32(f.cloud_stride),2u)==vec2u(f.sweep))){return;}
    let size=vec3f(textureDimensions(air_out));
    let clip=(vec2f(id.xy)+.5)/f.cloud_size*vec2f(2.,-2.)+vec2f(-1.,1.);
    let d=normalize(f.look.xyz+clip.x*f.right.xyz+clip.y*f.up.xyz);
    let origin=f.previous_world*vec4f(-f.advection.x,0.,-f.advection.y,1.);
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
    let beam=warm*f.light.rgb*(.068+.062*phase(mu,.63));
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
            if(h>0. && p.y<base+column_height){
                mass=max(0.,cloud_lod(p,h,t)-.0002);
            }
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
                let fog_light=vec3f(.21,.31,.46)*f.ambient.rgb*mix(1.,.36,shade)+warm*f.light.rgb*sunlit*(.24+.076*forward);
                source+=fog*fog_light;
                if(mass>0.){
                    source+=cloud_extinction*mass*cloud_light(p,h,light,sunlit,forward,mu,mass,t);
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
