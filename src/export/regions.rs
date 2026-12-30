//! Adapter for pre-existing 0.1.1 regions. Both exporters use the same paint order.
use super::{Sheet,outline::{Point,Seg,Sub}};
use crate::{ink::Rgba,model::{Content,Object}};
use std::path::Path;

pub(super) enum Layer {
    Fill(Rgba,Vec<Sub>),
    Region([f32;4],eframe::egui::ColorImage),
}

fn contour([x,y,w,h]:[f32;4],ellipse:bool,reverse:bool)->Sub{
    let mut vertices=if ellipse {
        (0..96).map(|i|{
            let a=std::f32::consts::TAU*i as f32/96.;
            [x+w*(1.+a.cos())/2.,y+h*(1.+a.sin())/2.]
        }).collect()
    }else{vec![[x,y],[x+w,y],[x+w,y+h],[x,y+h]]};
    if reverse{vertices.reverse();}
    Sub{start:vertices[0],segs:vertices.into_iter().skip(1).map(Seg::Line).collect()}
}

struct Letters{
    paths:Vec<Sub>,
    origin:Point,
    scale:f32,
    last:Point,
}
impl Letters{
    fn pos(&self,x:f32,y:f32)->Point{[self.origin[0]+x*self.scale,self.origin[1]-y*self.scale]}
    fn push(&mut self,s:Seg,point:Point){
        if let Some(sub)=self.paths.last_mut(){sub.segs.push(s);}
        self.last=point;
    }
}
impl ttf_parser::OutlineBuilder for Letters{
    fn move_to(&mut self,x:f32,y:f32){
        self.last=self.pos(x,y);self.paths.push(Sub{start:self.last,segs:vec![]});
    }
    fn line_to(&mut self,x:f32,y:f32){
        let p=self.pos(x,y);self.push(Seg::Line(p),p);
    }
    fn quad_to(&mut self,x1:f32,y1:f32,x:f32,y:f32){
        let c=self.pos(x1,y1);
        let p=self.pos(x,y);
        let control=|a:Point|[(a[0]+2.*c[0])/3.,(a[1]+2.*c[1])/3.];
        self.push(Seg::Curve(control(self.last),control(p),p),p);
    }
    fn curve_to(&mut self,x1:f32,y1:f32,x2:f32,y2:f32,x:f32,y:f32){
        let p=self.pos(x,y);
        self.push(Seg::Curve(self.pos(x1,y1),self.pos(x2,y2),p),p);
    }
    fn close(&mut self){}
}

fn letters(o:&Object,hand:Option<&[u8]>)->Result<Vec<Sub>,String>{
    let font=if o.original.is_empty(){None}else{hand}.and_then(|bytes|ttf_parser::Face::parse(bytes,0).ok())
        .or_else(||ttf_parser::Face::parse(include_bytes!("../../assets/inter_variable.ttf"),0).ok()).ok_or("Missing font")?;
    let glyphs:Vec<_>=o.text.chars().map(|c|{
        let id=font.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0));
        (id,font.glyph_hor_advance(id).unwrap_or(0) as f32)
    }).collect();
    let [x,y,w,h]=o.rect;
    let height=font.height() as f32;
    let scale=(w/glyphs.iter().map(|g|g.1).sum::<f32>().max(1.)).min(h/height.max(1.));
    let mut out=Letters{paths:vec![],origin:[x,y+(h-scale*height)/2.+scale*font.ascender() as f32],scale,last:[0.;2]};
    for (id,advance) in glyphs{
        font.outline_glyph(id,&mut out);
        out.origin[0]+=scale*advance;
    }
    Ok(out.paths)
}

pub(super) fn layers(sheet:&Sheet,assets:&Path)->Result<Vec<Layer>,String>{
    let mut result=vec![];
    let hand=if sheet.objects.iter().any(|o|!o.original.is_empty()){
        std::env::var_os("WINDIR").and_then(|dir|std::fs::read(Path::new(&dir).join("Fonts/segoepr.ttf")).ok())
    }else{None};
    for o in sheet.objects {
        if let Some(src)=o.source{result.push(Layer::Fill(o.background,vec![contour(src,false,false)]));}
    }
    for o in sheet.objects{
        match o.kind{
            Content::Text=>result.push(Layer::Fill(o.color,letters(o,hand.as_deref())?)),
            Content::Picture=>{
                let pdf=sheet.pdf.ok_or("Missing source document")?;
                let src=o.source.ok_or("Missing source region")?;
                let pixels=crate::pdf::region(&assets.join(&pdf.asset),pdf.index,sheet.size,src).ok_or("Cannot read source region")?;
                result.push(Layer::Region(o.rect,pixels));
            }
            Content::Ellipse|Content::Rectangle=>{
                let ellipse=o.kind==Content::Ellipse;
                let [x,y,w,h]=o.rect;
                let d=o.width.min(w.min(h)).max(0.);
                let k=if ellipse{d/2.}else{0.};
                result.push(Layer::Fill(o.fill,vec![contour(o.rect,ellipse,false)]));
                if d>0. {
                    let mut ring=vec![contour([x-k,y-k,w+2.*k,h+2.*k],ellipse,false)];
                    let inset=d-k;
                    if w.min(h)>2.*inset{ring.push(contour([x+inset,y+inset,w-2.*inset,h-2.*inset],ellipse,true));}
                    result.push(Layer::Fill(o.color,ring));
                }
            }
        }
    }
    Ok(result)
}
