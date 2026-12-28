use image::{DynamicImage, Rgba, RgbaImage};
fn smoothstep(x: f32) -> f32 { let t=x.clamp(0.0,1.0); t*t*(3.0-2.0*t) }
pub fn correct_rgba8(image: &mut RgbaImage, width: u32) -> Result<(),String> {
 let (w,h)=image.dimensions();
 if w<4 || h==0 || width==0 || width>w/8 { return Err("Correction width must be between 1 and one eighth of the image width".into()); }
 for y in 0..h { for i in 0..width {
  let lx=i; let rx=w-1-i; let a=*image.get_pixel(lx,y); let b=*image.get_pixel(rx,y);
  let k=1.0-smoothstep(i as f32/width as f32); let mut left=[0u8;4]; let mut right=[0u8;4];
  for c in 0..4 { let mean=(a[c] as f32+b[c] as f32)*0.5; left[c]=(a[c] as f32*(1.0-k)+mean*k).round() as u8; right[c]=(b[c] as f32*(1.0-k)+mean*k).round() as u8; }
  image.put_pixel(lx,y,Rgba(left)); image.put_pixel(rx,y,Rgba(right));
 }}
 Ok(())
}
pub fn correct_float_rgb(image: &mut image::Rgb32FImage, width:u32)->Result<(),String>{
 let (w,h)=image.dimensions();
 if w<4 || h==0 || width==0 || width>w/8 { return Err("Correction width must be between 1 and one eighth of the image width".into()); }
 for y in 0..h { for i in 0..width {
  let lx=i; let rx=w-1-i; let a=*image.get_pixel(lx,y); let b=*image.get_pixel(rx,y); let k=1.0-smoothstep(i as f32/width as f32);
  let mut l=[0.0;3]; let mut r=[0.0;3]; for c in 0..3 { let m=(a[c]+b[c])*0.5; l[c]=a[c]*(1.0-k)+m*k; r[c]=b[c]*(1.0-k)+m*k; }
  image.put_pixel(lx,y,image::Rgb(l)); image.put_pixel(rx,y,image::Rgb(r));
 }}
 Ok(())
}
pub fn correct_dynamic(source:DynamicImage,width:u32)->Result<DynamicImage,String>{
 match source {
  DynamicImage::ImageRgb32F(mut v)=>{correct_float_rgb(&mut v,width)?;Ok(DynamicImage::ImageRgb32F(v))}
  DynamicImage::ImageRgba32F(v)=>{let mut rgb=DynamicImage::ImageRgba32F(v).to_rgb32f();correct_float_rgb(&mut rgb,width)?;Ok(DynamicImage::ImageRgb32F(rgb))}
  other=>{let mut rgba=other.to_rgba8();correct_rgba8(&mut rgba,width)?;Ok(DynamicImage::ImageRgba8(rgba))}
 }
}
#[cfg(test)] mod tests { use super::*; #[test] fn edges_converge(){let mut i=RgbaImage::from_fn(32,2,|x,_|if x<16{Rgba([0,0,0,255])}else{Rgba([200,200,200,255])});correct_rgba8(&mut i,4).unwrap();assert_eq!(i.get_pixel(0,0),i.get_pixel(31,0));} #[test] fn rejects_wide_band(){let mut i=RgbaImage::new(16,8);assert!(correct_rgba8(&mut i,3).is_err());} }