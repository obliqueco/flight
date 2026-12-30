fn stripe(distance_to_line:f32,half_width:f32,aa:f32)->f32{
    return (1.-smoothstep(half_width-aa,half_width+aa,abs(distance_to_line)))*min(1.,half_width/aa);
}

fn runway_number(p:vec2f,north:bool,aa:f32)->f32{
    let x=select(p.x,-p.x,north);
    let q=vec2f(abs(x)-5.,p.y);
    let vertical=stripe(abs(q.x)-3.,.66,aa)*stripe(q.y,8.,aa);
    let horizontal=stripe(q.x,3.65,aa)*stripe(min(abs(q.y),abs(abs(q.y)-8.)),.85,aa);
    if(north && x<0.){return stripe(q.x,.78,aa)*stripe(q.y,8.8,aa);}
    let missing=!north && q.x>0. && (x<0. || q.y>0.);
    return max(horizontal,select(vertical,0.,missing));
}

// After dark the lamps bloom, so they lead a pilot in from far out.
fn runway_lamp(d:f32,size:f32,aa:f32)->f32{
    let wide=.3+2.*aa*aa;
    let glow=.35*exp(-.7*d)+2.2*exp(-d*d/wide)*max(.25,.3/wide);
    return stripe(d,size,aa)*(1.+3.*f.light.w)+f.light.w*glow;
}

fn field_lamp(v:Varyings,view:vec3f,dist:f32)->vec3f{
    let kind=v.params.y;
    let p=v.local;
    let r=length(v.uv*2.-1.);
    if(r>=1.){discard;}
    var color=pow(v.color.rgb,vec3f(2.2));
    var power=mix(2.5,3.6,f.light.w);
    if(kind==3. || kind==7.){
        if(view.z*sign(p.z)<.3){discard;}
        power*=mix(3.2,1.1,f.light.w);
        if(kind==7.){
            let threshold=radians(3.5-(abs(p.x)-52.)/24.);
            let white=smoothstep(threshold-.0009,threshold+.0009,view.y);
            color=mix(vec3f(1.,.009,.002),color,white);
        }
    }else if(kind==5.){
        power*=.18+2.*(1.-smoothstep(.05,.12,abs(fract(.72*f.eye.w)-.5)));
    }else if(kind==6.){
        power*=.21+.6*f.light.w;
    }
    let profile=exp(-4.8*r*r)+.07*f.light.w*exp(-1.8*r*r);
    let fall=1.-smoothstep(1400.,3900.,dist);
    return power*color*profile*fall;
}

fn fence_wire(p:vec3f,px:vec3f,py:vec3f,dist:f32){
    let along=select(p.z,p.x,abs(p.z)>2351.);
    let pixel=max(length(px),length(py));
    let post=abs(fract(along/3.+.5)-.5)*3.;
    let rail=min(abs(p.y-2.32),abs(p.y-.14));
    let brace=abs(abs(fract(along/24.)-.5)*24.-1.22*(2.32-p.y));
    if((min(post,brace)<.037 && p.y<2.34) || rail<.04){return;}
    if(p.y>2.32){
        if(abs(fract((p.y-2.32)*9.+.5)-.5)>.071){discard;}
    }else{
        let diamond=abs(fract(vec2f(along+p.y,along-p.y)/.144+.5)-.5);
        let fade=1.-smoothstep(.032,.093,pixel);
        if(min(diamond.x,diamond.y)>.029*fade || dist>115.){discard;}
    }
}

fn apron_axis(p:vec2f)->vec2f{
    if(p.x<0.){return vec2f(32.,1056.)-p;}
    return p-vec2f(0.,select(-1750.,1750.,p.y>=0.));
}

fn stand_point(p:vec2f)->vec2f{
    let q=apron_axis(p);
    return q-vec2f(0.,128.*clamp(round(q.y/128.),-1.,1.));
}

fn apron_distance(point:vec2f)->f32{
    let q=abs(apron_axis(point)-vec2f(164.,0.))-vec2f(39.,182.);
    return length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-16.;
}

fn station_distance(p:vec2f)->f32{
    let q=abs(p+vec2f(110.,38.))-vec2f(41.,52.);
    return length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-8.;
}

fn service_lane(p:vec2f)->f32{
    let z=abs(p.y);
    let x=165.+15.*sin(z*.004)+6.*sin(z*.009);
    return max(abs(p.x-x)-3.2,z-1640.);
}

fn yard_shadow(p:vec2f,center:vec2f,half_size:vec2f,height:f32)->f32{
    let ray=f.key.xz*height/max(.09,f.key.y);
    let q=p-center;
    let side=vec2f(-ray.y,ray.x)/max(.001,length(ray));
    let delta=abs(q+.5*ray)-half_size-.5*abs(ray);
    let flank=abs(dot(q,side))-dot(half_size,abs(side));
    let width=.11+.055*length(max(abs(q)-half_size,vec2f(0.)));
    return 1.-smoothstep(-width,width,max(flank,max(delta.x,delta.y)));
}

fn yard_contact(p:vec2f)->f32{
    if(abs(p.x)>230. || abs(p.x)<88.){return 1.;}
    if(abs(p.y+40.)<36. && p.x< -93.){
        let wall=length(max(abs(p+vec2f(126.,40.))-vec2f(16.,32.),vec2f(0.)));
        let parking=abs(p.x+99.)-2.8;
        let dz=min(abs(abs(p.y+55.)-5.),abs(p.y+30.));
        return (.4+.6*smoothstep(0.,2.,wall))*(.48+.52*smoothstep(.3,1.6,max(parking,dz)));
    }
    let q=stand_point(p);
    if(abs(q.x-183.)>39. || abs(q.y)>55.){return 1.;}
    let wall=length(max(abs(q-vec2f(199.,0.))-vec2f(19.,29.),vec2f(0.)));
    let office=length(max(abs(q-vec2f(201.,36.))-vec2f(13.,7.),vec2f(0.)));
    let truck=vec2f(abs(q.x-172.)-3.,q.y-46.);
    let tyre=length((abs(truck)-vec2f(1.03,2.))*vec2f(1.35,1.));
    let tug=length(max(abs(q-vec2f(152.,39.))-vec2f(4.,.8),vec2f(0.)));
    let chassis=length(max(abs(truck)-vec2f(.9,2.65),vec2f(0.)));
    return (.32+.68*smoothstep(0.,2.,min(wall,office)))*
        (.46+.54*smoothstep(0.,1.18,min(tug,chassis)))*(.22+.78*smoothstep(.1,.65,tyre));
}

fn distance_board_shadow(p:vec2f,side:f32)->f32{
    let n=round((f.scene.field.y+side*p.y)/304.8);
    let east=side<0. && n!=10. && n!=14.;
    let board=vec2f(select(-48.,48.,east),side*(304.8*n-f.scene.field.y));
    if(n<1. || n>14. || any(abs(p-board)>vec2f(21.))){return 0.;}
    let base=board-.25*f.key.xz/max(.09,f.key.y);
    return yard_shadow(p,base,vec2f(select(.725,1.025,n>=10.),.11),1.5);
}

fn airfield_shadow(p:vec2f)->f32{
    let z=sign(p.y);
    if(abs(abs(p.x)-48.)<21.){
        let board=max(distance_board_shadow(p,1.),distance_board_shadow(p,-1.));
        if(board>0.){return 1.-.9*board;}
    }
    if(abs(p.x-53.)<21.){
        let station=select(select(68.,635.,abs(p.y)>350.),select(1240.,1980.,abs(p.y)>1590.),abs(p.y)>940.);
        if(abs(abs(p.y)-station)<21.){
            let sign_base=vec2f(53.,station*z)-.53*f.key.xz/max(.09,f.key.y);
            return 1.-.88*yard_shadow(p,sign_base,vec2f(1.6,.12),.98);
        }
    }
    let reach=f.key.xz/max(.09,f.key.y);
    if(all(abs(p-vec2f(-78.,1600.*z)+4.*reach)<6.+4.*abs(reach))){
        let base=vec2f(-78.,1600.*z);
        let pole=yard_shadow(p,base,vec2f(.09),8.);
        let tip=p-base+8.*f.key.xz/max(.09,f.key.y);
        let wind=normalize(f.front.zw+vec2f(.001,0.));
        let t=clamp(dot(tip,wind),0.,4.4);
        let sock=1.-smoothstep(.12,.82,length(tip-wind*t)+t*.065);
        return 1.-.8*max(pole,sock);
    }
    if(all(abs(p+17.*reach+vec2f(126.,44.))<vec2f(38.,38.)+17.*abs(reach)) && abs(p.y)<480.){
        let tower=yard_shadow(p,vec2f(-126.,-53.),vec2f(6.),34.);
        let cab=yard_shadow(p,vec2f(-126.,-53.)-reach*28.,vec2f(9.),7.);
        let garage=yard_shadow(p,vec2f(-126.,-40.),vec2f(16.,32.),6.3);
        let truck=select(-55.+5.*sign(p.y+55.),-30.,p.y> -40.);
        let van=yard_shadow(p,vec2f(-99.,truck),vec2f(3.2,1.23),2.65);
        return 1.-.96*max(max(tower,cab),max(garage,van));
    }
    if(abs(p.x)>405. || abs(p.y)>2130. || (p.x<0. && p.y<640.)){return 1.;}
    let mid=p+6.5*reach;
    let row=stand_point(mid);
    let hangar=yard_shadow(row-6.5*reach*sign(mid.x),vec2f(199.,0.),vec2f(19.,29.),13.*sign(mid.x));
    let spot=stand_point(p);
    let side=sign(p.x);
    if(any(abs(spot-vec2f(183.,42.))>vec2f(37.,17.)+5.*abs(reach))){return 1.-.96*hangar;}
    let office=yard_shadow(spot,vec2f(201.,36.),vec2f(13.,7.),4.9*side);
    let vans=max(yard_shadow(spot,vec2f(169.,47.),vec2f(1.25,4.3),2.8*side),
                 yard_shadow(spot,vec2f(175.,46.),vec2f(1.25,3.2),2.55*side));
    let tug=yard_shadow(spot,vec2f(152.,39.),vec2f(4.,1.),1.56*side);
    return 1.-.96*max(max(office,hangar),max(vans,tug));
}

fn turnout(p:vec2f)->vec2f{
    let z=abs(p.y);
    let t=saturate((z-select(685.,845.,p.y>0.))/236.);
    let ramp=(p.x-122.*t*t*(3.-2.*t))*inverseSqrt(1.+pow(732./236.*t*(1.-t),2.));
    let bend=length(vec2f(max(0.,abs(p.x-61.)-19.),max(0.,z-2000.)))-42.;
    return vec2f(ramp,bend);
}

fn fillet(a:f32,b:f32,r:f32)->f32{
    let overlap=max(r-abs(a-b),0.);
    return min(a,b)-.25*overlap*overlap/r;
}

const runway_half_width=43.;

fn pavement_distance(p:vec2f)->f32{
    let z=abs(p.y);
    let route=turnout(p);
    let taxi=select(abs(p.x-122.),abs(route.y),z>=2000.)-13.;
    let apron=apron_distance(p);
    let ramp=max(abs(route.x)-12.,max(abs(p.x-61.)-52.,abs(z-875.)-250.));
    let crossing=max(abs(p.x-16.)-106.,z-13.);
    let west=max(abs(p.x+45.)-45.,abs(abs(p.y-1056.)-166.)-13.);
    let strip=-fillet(runway_half_width-abs(p.x),f.scene.field.y+76.-z,30.);
    let link=min(min(crossing,ramp),west);
    let spine=min(fillet(taxi,apron,26.),station_distance(p));
    let joined=fillet(strip,spine,36.*smoothstep(1940.,1990.,z)+1.);
    return min(fillet(joined,link,24.),service_lane(p));
}

fn pavement_coverage(p:vec2f,verge:f32,px:vec2f,py:vec2f,footprint:f32)->f32{
    let aa=clamp(.48*footprint,.12,2.5);
    let local=1.-smoothstep(-aa,aa,verge);
    if(footprint<=3.){return local;}
    let axis=select(px,py,dot(px,px)<dot(py,py))*min(.5,60./footprint);
    let ends=vec2f(pavement_distance(p-axis),pavement_distance(p+axis));
    let slope=abs(ends-verge);
    let width=clamp(2.*max(slope.x,slope.y),aa,60.);
    let coverage=1.-smoothstep(vec3f(-width),vec3f(width),vec3f(ends,verge));
    return mix(local,dot(coverage,vec3f(.25,.25,.5)),smoothstep(3.,8.,footprint));
}

fn wet_pavement(color:vec3f,view:vec3f,footprint:f32,paved:f32,water:f32)->vec3f{
    let damp=color*mix(vec3f(1.),vec3f(.61,.64,.69),water*(.56+.44*paved));
    let rough=mix(.17,.38,smoothstep(3.,48.,footprint));
    let sky=environment_light(vec3f(-view.x,abs(view.y),-view.z),rough);
    let fresnel=.02+.98*pow(1.-saturate(view.y),5.);
    let film=.32*water*(1.+water*water)/(1.+.008*footprint);
    return mix(damp,sky,fresnel*film*paved);
}

fn stand_lines(q:vec2f,aa:f32)->vec3f{
    var white=0.;
    var gold=0.;
    var red=0.;
    let x=q.x;
    let z=abs(q.y);
    if(x>121. && x<180.){
        let arc=length(vec2f(min(0.,x-140.),min(0.,z-18.)))-18.;
        if(z<18.){gold=stripe(arc,.19,aa);}
        if(x>138.){
            gold=max(gold,stripe(x-164.,.22,aa)*stripe(z,3.,aa));
            gold=max(gold,stripe(x-157.,.15,aa)*stripe(z,1.7,aa));
            let safety=abs(vec2f(x-159.,z))-vec2f(19.,24.);
            let border=max(safety.x,safety.y);
            if(x>149. || z>14.){white=stripe(border,.14,aa);}
            red=stripe(border-.53,.18,aa)*smoothstep(140.,146.,x);
        }
        if(q.y>31. && q.y<55.){
            let bay=abs(q.y-43.)-10.;
            let slot=abs(x-172.)-6.;
            white=max(white,stripe(max(slot,bay),.12,aa));
            white=max(white,stripe(x-172.,.11,aa)*stripe(q.y-43.,10.,aa));
            let hatch=max(abs(x-161.)-3.5,bay);
            if(hatch<0.){gold=stripe((fract((x+q.y)/2.4)-.5)*2.4,.21,aa);}
            gold=max(gold,stripe(hatch,.14,aa));
        }
        if(q.y< -36. && q.y> -55. && x>142.){
            let limit=abs(q.y+45.)-7.;
            white=stripe(limit,.16,aa);
            if(limit<0.){
                white=max(white,stripe((fract((x-142.)/6.)-.5)*6.,.13,aa));
            }
        }
    }
    return vec3f(white,gold,red);
}

fn holding_lines(x:f32,across:f32,wide:vec2f)->f32{
    let solid=stripe(abs(x-68.8)-.42,.18,wide.x);
    let broken=stripe(abs(x-66.9)-.42,.18,wide.x);
    let dash=stripe((fract(across/2.1)-.5)*2.1,.62,wide.y);
    return max(solid,broken*dash)*stripe(across,10.8,wide.y);
}

fn airfield(p:vec2f,view:vec3f,beam:f32,px:vec3f,py:vec3f,wet:f32)->vec4f{
    if(f.eye.y<0.){
        return vec4f(land_light(vec3f(.08),vec3f(0,1,0),beam,8.),wet);
    }
    let footprint=max(length(px),length(py));
    let x=abs(p.x);
    let end=f.scene.field.y-abs(p.y);
    let aa=clamp(footprint*.38,.025,2.);
    let wide=clamp(.6*(abs(px.xz)+abs(py.xz)),vec2f(.02),vec2f(2.));
    let weathering=mat2x2f(.8,.6,-.6,.8)*p;
    let patches=.6*noise(weathering*.029)+.4*noise(p*.091+weathering*.038);
    var base=vec3f(0.);
    var tilt=vec2f(0.);
    var rough=.95;
    let taxi=abs(apron_axis(p).x-122.);
    let apron=apron_distance(p)<0.;
    let station=station_distance(p)<0.;
    let z=abs(p.y);
    let road=p.x>135. && service_lane(p)<3. && !apron;
    var route=vec2f(1e4);
    let bend=z>=2000. && p.x>=0.;
    let ramp=z>660. && z<1100. && p.x>1.;
    if(bend || ramp || (p.x>28. && p.x<=runway_half_width)){
        route=turnout(p);
    }
    let taxiway=!road && (x>runway_half_width || (x>28. && (z<16. || any(abs(route)<vec2f(14.)))));
    let runway=x<36. && end>=0.;
    var lights=vec3f(0);
    var film=wet;
    {
        var grit=vec3f(0.);
        if(footprint<.1){
            let samples=surface_patches(p*.5);
            grit=samples.weights.x*micro_surface(12,samples.a,px.xz*.5,py.xz*.5)
                +samples.weights.y*micro_surface(12,samples.b,px.xz*.5,py.xz*.5)
                +samples.weights.z*micro_surface(12,samples.c,px.xz*.5,py.xz*.5);
        }
        let grain=saturate(.56+.58*grit.z);
        let paving=noise(p*vec2f(.13,.004));
        let streaks=noise(p*vec2f(.76,.025));
        let binder=mix(vec3f(.049,.053,.059),vec3f(.102,.102,.097),.58*paving+.42*patches);
        base=binder*(.69+.38*grain+.22*streaks);
        tilt=.74*grit.xy;
        rough=.76+.16*grit.z+.07*paving;
        if(apron || station){
            let stain=.55*patches+.3*noise(weathering*.17)+.15*noise(p*.51);
            let slab=floor(p/6.);
            let joint=6.*abs(fract(p/6.+.5)-.5);
            let seam=max(stripe(joint.x,.025,wide.x),stripe(joint.y,.025,wide.y));
            base=vec3f(.194,.189,.175)*(.38+.4*grain+.43*stain+.17*hash(slab))*(1.-.48*seam);
            let q=stand_point(p);
            let spill=length(vec2f((q.x-159.)*.73,q.y)+3.6*(patches-.5));
            base*=1.-.36*(1.-smoothstep(2.,9.,spill))*(.48+stain);
            if(f.light.w>0. && abs(q.y)<28.){
                let pool=vec2f(q.x-174.,clamp(round(q.y*.1),-2.,2.)*10.-q.y);
                lights+=vec3f(.12,.091,.056)*f.light.w*exp(-dot(pool,pool)*.009);
            }
        }
        if(road){
            let tracks=abs(service_lane(p)+2.3);
            base=vec3f(.114,.102,.086)*(.55+.55*grain+.3*patches+.15*smoothstep(.04,.55,tracks));
        }
        if(footprint<.35){
            let aggregate=micro_surface(14,p.yx*.13,px.zx*.13,py.zx*.13);
            let stone=grain_scan(p/17.+.15*patches,0,px.xz/17.,py.xz/17.);
            let fade=1.-smoothstep(.06,.35,footprint);
            let flecks=clamp(stone.z-.93,-.55,.55);
            base*=1.+fade*(.31*flecks+.35*aggregate.z);
            tilt+=fade*(.18*stone.xy+.27*aggregate.yx);
            rough+=fade*.11*aggregate.z;
        }
        var white=0.;
        var gold=0.;
        var red=0.;
        var deposit=0.;
        if(runway){
            if(end>72. && end<1340.){
                let lane=abs(p.x-1.6*(noise(vec2f(p.y*.009,4.3))-.5));
                let axle=lane-3.1;
                let rubber=exp(-.055*axle*axle)+.24*exp(-.32*abs(lane-8.));
                let scuffs=.24+.49*streaks+.27*noise(p*vec2f(3.,.043));
                deposit=rubber*scuffs*smoothstep(72.,300.,end)*(1.-smoothstep(410.,1340.,end));
            }
            if(abs(p.y+1320.)<87.){
                let repair=p.x+15.+3.*noise(vec2f(p.y*.005,9.));
                let edge=max(abs(repair)-6.2,abs(p.y+1320.)-84.)+.39*(patches-.5);
                let resurfaced=1.-smoothstep(-aa,aa,edge);
                base*=1.-.29*resurfaced;
                rough-=.09*resurfaced;
            }
            if(footprint<.65 && patches>.55){
                let fault=abs(noise(p*vec2f(.48,.087)+.18*weathering)-.48);
                let seal=(1.-smoothstep(.003,.012+.2*footprint,fault))*smoothstep(.55,.79,patches);
                base*=1.-.47*seal*(1.-smoothstep(.04,.65,footprint));
            }
            base*=1.-.81*deposit;
            rough-=.19*deposit;
            white=stripe(x-32.,.36,wide.x);
            if(end>119.){
                let dash=abs(fract((p.y+15.)/60.)-.5)*60.;
                white=max(white,stripe(x,.46,wide.x)*stripe(dash,15.,wide.y));
                white=max(white,stripe(x-13.,3.4,wide.x)*stripe(end-320.,23.,wide.y));
                let bars=stripe(abs(x-13.)-1.55,.78,wide.x);
                white=max(white,bars*stripe(min(abs(end-160.),min(abs(end-475.),abs(end-625.))),12.,wide.y));
            }else{
                white=max(white,stripe(end-3.,1.,aa));
                let keys=stripe(fract(x/4.)-.5,.255,wide.x/4.);
                if(x>3. && x<31.){white=max(white,keys*stripe(end-28.,15.,wide.y));}
                white=max(white,runway_number(vec2f(p.x,end-80.),p.y<0.,aa));
            }
        }else if(taxiway){
            if((p.x>0. && z<2000.) || (apron && abs(p.y-1056.)<166.)){gold=stripe(taxi,.21,wide.x);}
            if(apron){
                let marks=stand_lines(stand_point(p),aa);
                white=marks.x;
                gold=max(gold,marks.y);
                red=marks.z;
            }else if(station){
                let gate=abs(fract(p.y*.1+.5)-.5)*10.;
                if(p.x< -83. && p.x> -110. && abs(p.y+40.)<25.){
                    white=stripe(gate-4.8,.16,wide.y);
                    gold=stripe(gate,.16,wide.y);
                }
                red=stripe(p.x+82.,.2,wide.x)*stripe(p.y+40.,27.,wide.y);
            }else if(x>44. && footprint<4.){
                let border=abs(pavement_distance(p)+1.7)-.32;
                gold=max(gold,stripe(border,.115,aa));
            }
        }else if(!road){
            base=mix(base,vec3f(.15,.135,.113)*(.65+.6*grain),.46+.21*patches);
            if(end<0. && x<26.){gold=stripe((fract((end+.7*x)/24.)-.5)*24.,.8,aa);}
        }
        if(bend){
            gold=max(gold,stripe(route.y,.2,aa));
        }
        if(ramp){
            gold=max(gold,stripe(route.x,.2,aa));
        }
        if(z<30. && p.x>= -90. && p.x<=122.){
            let corner=length(vec2f(max(0.,abs(x-61.)-31.),30.-z))-30.;
            gold=max(gold,stripe(corner,.2,aa));
        }
        let west=abs(p.y-1056.)-166.;
        if(p.x<0. && p.x>= -90.){
            if(abs(west)<29.){
                let arc=length(vec2f(max(0.,abs(x-45.)-21.),24.+select(-west,west,x>45.)))-24.;
                gold=max(gold,stripe(arc,.21,aa));
            }
        }
        var link=1e4;
        if(z<14.){link=p.y;}
        if(p.x<0. && abs(west)<14.){link=west;}
        if(bend && abs(route.y)<14.){link=route.y;}
        if(ramp && abs(route.x)<14.){link=route.x;}
        if(x>44. && x<99. && abs(link)<14.){
            gold=max(gold,holding_lines(x,link,wide));
            if(x>70. && x<93. && !bend){
                gold=max(gold,stripe(abs(link)-.82,.12,aa)*stripe((fract(x*.25)-.5)*4.,1.18,wide.x));
            }
            if(x>71. && x<77. && abs(abs(link)-6.)<3.65){
                red=1.;
                var right=-sign(p.x);
                if(ramp){right=sign(p.y);}
                if(bend){right=-sign(p.y);}
                if(p.x<0. && z>14.){right=sign(p.y-1056.);}
                let glyph=(link-6.*sign(link))*right*select(3.,-3.,p.y<0.);
                white=runway_number(vec2f(glyph,(74.-x)*3.7),p.y<0.,aa*3.);
            }
        }
        let wear=(.61+.25*grain+.21*patches)*(1.-.47*deposit);
        base=mix(base,vec3f(.51,.041,.018)*wear,red);
        base=mix(base,vec3f(.76,.77,.70)*wear,white);
        base=mix(base,vec3f(.93,.53,.046)*wear,gold);
        let marking=max(red,max(white,gold));
        let drainage=.095*(streaks-.5)+.085*(paving-.5)+.11*(grain-.56);
        film=saturate(wet*(.97+drainage*(1.-smoothstep(.2,2.,footprint))-.11*deposit-.08*marking));
        tilt*=1.-.32*marking-.31*wet;
        base*=1.-.24*wet;
        rough=clamp((rough-.12*marking)*(1.-.61*wet),.18,1.);
    }
    if(end>0. && abs(x-33.5)<7.){
        let lamp=length(vec2f(x-33.5,(fract(p.y/48.+.5)-.5)*48.));
        lights=vec3f(1.15,1.07,.89)*runway_lamp(lamp,.20,aa);
    }
    if(abs(end-5.)<4. && x<34.){
        let lamp=length(vec2f((fract(x/3.5+.5)-.5)*3.5,end-5.));
        lights=select(vec3f(.08,1.6,.42),vec3f(2.,.06,.03),view.z*p.y<0.)*runway_lamp(lamp,.25,aa);
    }
    let normal=normalize(vec3f(tilt.x,1.,-tilt.y));
    let fill=local_light(vec3f(p.x+f.scene.field.x-f.region.x,8.,p.y-f.region.y),normal)
        +vec3f(.29,.40,.56)*sky_fill(normal,8.)+vec3f(.20,.18,.14)*f.light.w;
    var color=lights+base*fill;
    let nl=saturate(dot(normal,f.key.xyz));
    if(beam*nl>0.){color+=beam*sunlight_brdf(base,normal,view,rough,0.,nl,f.light.rgb);}
    return vec4f(color,film);
}
