//! Integrations with the rest of Windows: Office applications through COM automation, the Windows
//! share sheet (Teams, Mail, nearby sharing…), cloud sync folders (OneDrive, Dropbox, Google Drive),
//! PDF import (printer capture) and a self-contained HTML share page. Nothing is uploaded by Phosframe.

pub mod cloud;
pub mod dispatch;
pub mod html;
pub mod office;
pub mod pdf;
pub mod share;
