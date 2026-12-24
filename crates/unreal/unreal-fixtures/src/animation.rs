// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{package_of, Export, Import};

/// A fixture animation package: one notify object of the class `notify`, and the packages it imports, which an
/// animation notify applying material controllers imports.
#[derive(Clone, Default)]
pub struct Animation {
    /// The notify's class, as the package names it (`AnimNotifyStateAddMaterialControllerData_C`).
    pub notify: &'static str,
    /// The packages it imports, by path.
    pub imports: Vec<&'static str>,
}

impl Animation {
    /// Its `.uasset` and `.uexp`.
    pub fn package(&self) -> (Vec<u8>, Vec<u8>) {
        let mut names: Vec<&'static str> = vec!["None", "Package", "Notify", self.notify];
        names.extend(&self.imports);
        let mut imports: Vec<Import> = self.imports.iter().map(|path| Import { class: "Package", outer: 0, name: path }).collect();
        imports.push(Import { class: "None", outer: 0, name: self.notify });
        let class = -(imports.len() as i32);
        let exports = [Export { class, outer: 0, name: "Notify_0", flags: 0, data: Vec::new() }];
        package_of(&names, &imports, &exports, 1, 522, None)
    }
}
