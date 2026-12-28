use serde::Serialize;
#[derive(Debug,Clone,Serialize)] #[serde(rename_all="camelCase")] pub struct ValidationIssue{pub severity:String,pub code:String,pub message:String,pub recommendation:String}
#[derive(Debug,Clone,Serialize)] #[serde(rename_all="camelCase")] pub struct ValidationReport{pub path:String,pub width:u32,pub height:u32,pub format:String,pub bit_depth:String,pub is_equirectangular:bool,pub passed:bool,pub issues:Vec<ValidationIssue>}
pub fn validate(path:String,width:u32,height:u32,format:String,color_type:String)->ValidationReport{
 let mut issues=Vec::new();let ratio=width==height.saturating_mul(2);let float=color_type.contains("32F");
 let add=|v:&mut Vec<ValidationIssue>,s:&str,c:&str,m:&str,r:&str|v.push(ValidationIssue{severity:s.into(),code:c.into(),message:m.into(),recommendation:r.into()});
 if !ratio{add(&mut issues,"error","PROJECTION_RATIO","Dimensions are not 2:1 equirectangular.","Use a 2:1 panorama or select the correct projection.");}
 if width<512||height<256{add(&mut issues,"warning","LOW_RESOLUTION","Resolution may be too low for a high-quality environment map.","Aim for at least 2048×1024 for general-purpose assets.");}
 if width>16384||height>8192{add(&mut issues,"warning","VERY_HIGH_RESOLUTION","Image exceeds the conservative 16K panorama target.","Check target-engine and GPU texture limits.");}
 if !width.is_power_of_two()||!height.is_power_of_two(){add(&mut issues,"info","NON_POWER_OF_TWO","Dimensions are not powers of two.","Some older engines and texture pipelines may require power-of-two dimensions.");}
 if format.eq_ignore_ascii_case("jpeg")||format.eq_ignore_ascii_case("jpg"){add(&mut issues,"warning","LOSSY_SOURCE","JPEG is a lossy source format.","Prefer PNG, TIFF, HDR or EXR for editing and intermediate files.");}
 if float&&!["exr","openexr","hdr"].iter().any(|f|format.eq_ignore_ascii_case(f)){add(&mut issues,"warning","FLOAT_FORMAT","Floating-point pixels detected; verify output format preserves them.","Export to OpenEXR or Radiance HDR.");}
 let passed=!issues.iter().any(|i|i.severity=="error");
 ValidationReport{path,width,height,format,bit_depth:if float{"32-bit float".into()}else{color_type},is_equirectangular:ratio,passed,issues}
}
#[cfg(test)] mod tests{use super::*;#[test]fn accepts_2_to_1(){assert!(validate("a".into(),2048,1024,"Png".into(),"Rgba8".into()).passed);}#[test]fn rejects_wrong_ratio(){let r=validate("a".into(),1024,1024,"Png".into(),"Rgba8".into());assert!(!r.passed);assert_eq!(r.issues[0].code,"PROJECTION_RATIO");}}