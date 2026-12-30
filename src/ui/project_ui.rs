//! New project, compiler manager, build settings and virtual folder actions.

use super::*;
use crate::buildsys::{self, option_value};
use crate::compilers::{CompilerEntry, CompilerType, probe_version, windows_arch_warnings};
use crate::vbproj::{Category, VbProject, create_project};

impl Ctl {
    pub(super) fn open_vb_if_present(&self, root: &Path) -> bool {
        if !VbProject::is_project_dir(root) {
            self.model.update(|m| m.vb = None);
            return false;
        }
        match VbProject::load(root) {
            Ok(p) => {
                let root = p.root.clone();
                self.model.update(|m| {
                    m.root = Some(root.clone());
                    m.vb = Some(p);
                    m.expanded.clear();
                    if let Some(vb) = &m.vb {
                        for f in &vb.folders {
                            m.expanded.insert(vb.folder_key(&f.name));
                        }
                    }
                    m.sidebar_open = true;
                    m.rail = RailItem::Explorer;
                    m.refresh_tree();
                    m.status = format!("已打开工程 {}", root.display());
                });
                self.start_clangd(&root);
                if self.services.borrow().term.is_some() {
                    self.restart_terminal();
                }
                let main = root.join("src/main.c");
                if main.is_file() {
                    self.open_file_path(main);
                }
                true
            }
            Err(e) => {
                self.status(format!("无法打开工程: {e:#}"));
                false
            }
        }
    }

    pub(super) fn save_vb(&self) {
        let vb = self.model.with(|m| m.vb.clone());
        if let Some(vb) = vb {
            if let Err(e) = vb.save() {
                self.status(format!("保存工程失败: {e:#}"));
            }
        }
        self.model.update(|m| m.refresh_tree());
    }

    pub(super) fn show_panel(&self, panel: Panel) {
        self.model.update(|m| m.panel = panel);
    }

    pub(super) fn pick_new_project_dir(&self) {
        let c = self.clone();
        let picked = file_dialog().button_label("选择位置").open_folder();
        spawn(async move {
            if let Ok(Some(p)) = picked.await {
                c.model.update(|m| m.np_dir = p.to_string_lossy().to_string());
            }
        });
    }

    pub(super) fn create_new_project(&self) {
        let (name, parent_str, category, arch, compiler) = self.model.with(|m| {
            (
                m.np_name.trim().to_string(),
                m.np_dir.trim().to_string(),
                m.np_category,
                m.np_arch.clone(),
                m.np_compiler.clone(),
            )
        });
        if name.is_empty() {
            self.status("请输入项目名称");
            return;
        }
        let parent = if parent_str.is_empty() {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join("VoiletProjects"))
                .unwrap_or_else(|| PathBuf::from("VoiletProjects"))
        } else {
            PathBuf::from(parent_str)
        };
        let binding = compiler.split_once('|').and_then(|(k, v)| CompilerType::parse(k).map(|t| (t, v.to_string())));
        let dir = parent.join(&name);
        match create_project(&dir, &name, category, &arch, binding) {
            Ok(main) => {
                self.model.update(|m| m.panel = Panel::None);
                self.open_folder(dir);
                self.open_file_path(main);
            }
            Err(e) => self.status(format!("创建项目失败: {e:#}")),
        }
    }

    pub(super) fn add_compiler(&self) {
        let (kind, path, sysroot, msvc, sdk, mingw) = self.model.with(|m| {
            (
                m.cm_kind,
                m.cm_path.trim().to_string(),
                m.cm_sysroot.trim().to_string(),
                m.cm_msvc.trim().to_string(),
                m.cm_sdk.trim().to_string(),
                m.cm_mingw.trim().to_string(),
            )
        });
        if path.is_empty() {
            self.model.update(|m| m.cm_message = "请填写编译器路径".into());
            return;
        }
        let version = match probe_version(kind, Path::new(&path)) {
            Ok(v) => v,
            Err(e) => {
                self.model.update(|m| m.cm_message = format!("{e:#}"));
                return;
            }
        };
        let entry = CompilerEntry {
            kind,
            path: PathBuf::from(path),
            version: version.clone(),
            sysroot,
            msvc_path: msvc,
            sdk_path: sdk,
            mingw_path: mingw,
        };
        let mut warns = Vec::new();
        if matches!(kind, CompilerType::ClangMsvc | CompilerType::ClangMingw) {
            warns.extend(windows_arch_warnings(&entry, "64"));
            warns.extend(windows_arch_warnings(&entry, "32"));
        }
        let result = self.model.with(|m| m.compilers.clone());
        let mut reg = result;
        match reg.add(entry) {
            Ok(()) => {
                if let Err(e) = reg.save() {
                    self.model.update(|m| m.cm_message = format!("保存失败: {e:#}"));
                    return;
                }
                let mut msg = format!("已添加 {} {}", kind.label(), version);
                if !warns.is_empty() {
                    msg.push_str("。注意: ");
                    msg.push_str(&warns.join("；"));
                }
                self.model.update(|m| {
                    m.compilers = reg;
                    m.cm_message = msg;
                });
            }
            Err(e) => self.model.update(|m| m.cm_message = format!("{e:#}")),
        }
    }

    pub(super) fn pick_compiler_path(&self) {
        let c = self.clone();
        let picked = file_dialog().button_label("选择").open_file();
        spawn(async move {
            if let Ok(Some(p)) = picked.await {
                c.model.update(|m| m.cm_path = p.to_string_lossy().to_string());
            }
        });
    }

    pub(super) fn remove_compiler(&self, kind: CompilerType, version: String) {
        self.model.update(|m| {
            m.compilers.remove(kind, &version);
            let _ = m.compilers.save();
        });
    }

    pub(super) fn bind_compiler(&self, kind: CompilerType, version: String) {
        self.model.update(|m| {
            if let Some(vb) = m.vb.as_mut() {
                let cfg = vb.active_mut();
                cfg.compiler_type = kind.id().into();
                cfg.compiler_version = version;
            }
        });
        self.save_vb();
    }

    /// Starts a ninja build for a TOML project. Returns false if the caller should use the old path.
    pub(super) fn build_vb(&self, then_run: bool, rebuild: bool) -> bool {
        if self.model.with(|m| m.vb.is_none()) {
            return false;
        }
        if self.model.with(|m| m.building) {
            return true;
        }
        self.save_all_quiet();
        self.save_vb();
        let snapshot = self.model.with(|m| {
            let vb = m.vb.clone().unwrap();
            let cfg = vb.active().clone();
            (vb, cfg, m.compilers.clone())
        });
        let (vb, cfg, reg) = snapshot;
        let Some(kind) = cfg.compiler_kind() else {
            self.status("当前构建配置没有绑定编译器");
            self.model.update(|m| m.panel = Panel::Settings);
            return true;
        };
        let Some(entry) = reg.find(kind, &cfg.compiler_version).cloned() else {
            self.model.update(|m| {
                m.panel = Panel::Substitute;
                m.substitute_then_run = then_run;
                m.status = format!("找不到编译器 {} {}", kind.label(), cfg.compiler_version);
            });
            return true;
        };
        let (ninja, generated) = match buildsys::prepare_build(&vb, &cfg, &entry, rebuild) {
            Ok(pair) => pair,
            Err(e) => {
                self.status(format!("生成构建文件失败: {e:#}"));
                return true;
            }
        };
        self.start_clangd(&vb.root);
        let steps = vec![(ninja.to_string_lossy().to_string(), buildsys::ninja_args(&generated.build_dir))];
        let (rx, holder) = spawn_steps(steps, vb.root.clone(), None);
        {
            let mut svc = self.services.borrow_mut();
            svc.build_rx = Some(rx);
            svc.build_child = Some(holder);
        }
        self.model.update(|m| {
            m.building = true;
            m.output.clear();
            m.compiler_diags.clear();
            m.bottom_open = true;
            m.bottom_tab = BottomTab::Output;
            m.last_binary = Some(generated.output.clone());
            m.status = "正在构建…".into();
        });
        PENDING_RUN.with(|p| p.set(then_run && !vb.project.category.is_mcu() && vb.project.category != Category::LinuxCross));
        true
    }

    pub(super) fn clean_vb(&self) -> bool {
        let snap = self.model.with(|m| m.vb.clone());
        let Some(vb) = snap else { return false };
        match buildsys::clean(&vb, vb.active()) {
            Ok(()) => {
                self.model.update(|m| {
                    m.output = format!("已清理 {}\n", vb.active().name);
                    m.bottom_open = true;
                    m.bottom_tab = BottomTab::Output;
                    m.status = "已清理".into();
                });
            }
            Err(e) => self.status(format!("清理失败: {e:#}")),
        }
        true
    }

    pub(super) fn select_config(&self, name: String) {
        let root = self.model.with(|m| m.vb.as_ref().map(|vb| vb.root.clone()));
        self.model.update(|m| {
            if let Some(vb) = m.vb.as_mut() {
                vb.project.active_config = name;
            }
        });
        self.save_vb();
        if let Some(root) = root {
            self.start_clangd(&root);
        }
    }

    pub(super) fn add_config(&self) {
        self.model.update(|m| {
            if let Some(vb) = m.vb.as_mut() {
                let mut n = vb.configs.len() + 1;
                let mut name = format!("Config{n}");
                while vb.configs.iter().any(|c| c.name == name) {
                    n += 1;
                    name = format!("Config{n}");
                }
                let mut cfg = crate::vbproj::BuildConfiguration::new(&name, false);
                let active = vb.active().clone();
                cfg.compiler_type = active.compiler_type;
                cfg.compiler_version = active.compiler_version;
                vb.configs.push(cfg);
                vb.project.active_config = name;
            }
        });
        self.save_vb();
    }

    pub(super) fn set_common(&self, field: &'static str, value: String) {
        self.model.update(|m| {
            let Some(vb) = m.vb.as_mut() else { return };
            let c = &mut vb.active_mut().common;
            let list = |s: &str| s.split(|ch| ch == ',' || ch == '\n').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
            match field {
                "optimization" => c.optimization = value,
                "warnings" => c.warnings = value,
                "standard" => c.standard = value,
                "debug_info" => c.debug_info = value == "true",
                "includes" => c.includes = list(&value),
                "defines" => c.defines = list(&value),
                "lib_dirs" => c.lib_dirs = list(&value),
                "libs" => c.libs = list(&value),
                "extra_flags" => c.extra_flags = value,
                "extra_link_flags" => c.extra_link_flags = value,
                _ => {}
            }
        });
        self.save_vb();
    }

    pub(super) fn set_specific(&self, id: String, value: toml::Value) {
        self.model.update(|m| {
            let Some(vb) = m.vb.as_mut() else { return };
            let cfg = vb.active_mut();
            let kind = cfg.compiler_type.clone();
            if kind.is_empty() {
                return;
            }
            cfg.options.entry(kind).or_default().insert(id, value);
        });
        self.save_vb();
    }

    pub(super) fn virt_action_folder(&self) -> Option<String> {
        self.model.with(|m| {
            if let Some(f) = m.selected_folder.clone() {
                return Some(f);
            }
            m.vb.as_ref().and_then(|vb| vb.folders.first().map(|f| f.name.clone()))
        })
    }

    pub(super) fn add_files_to_folder(&self) {
        let Some(folder) = self.virt_action_folder() else {
            self.status("请先创建一个虚拟文件夹");
            return;
        };
        let c = self.clone();
        let picked = file_dialog().button_label("添加").open_files();
        spawn(async move {
            if let Ok(files) = picked.await {
                c.model.update(|m| {
                    if let Some(vb) = m.vb.as_mut() {
                        for f in files {
                            let _ = vb.add_file(&folder, &f);
                        }
                    }
                });
                c.save_vb();
            }
        });
    }
}

fn chip(label: impl Into<String>, active: bool, on: impl Fn() + 'static) -> impl IntoElement {
    let label = label.into();
    view()
        .px(px(10.0))
        .h(px(26.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || if active { theme().primary } else { theme().border })
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(move || if active { theme().secondary } else { theme().card })
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().accent))
        .on_press(move || on())
        .child(text(label).text_size(px(12.0)).text_color(move || if active { theme().secondary_foreground } else { theme().foreground }))
}

fn compiler_row(label: String, path: String, active: bool, on: impl Fn() + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || if active { theme().primary } else { theme().border })
        .cursor_pointer()
        .bg(move || if active { theme().secondary } else { theme().card })
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().accent))
        .on_press(move || on())
        .child(
            text(if active { "●" } else { "○" })
                .text_size(px(11.0))
                .text_color(move || if active { theme().primary } else { theme().muted_foreground }),
        )
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(move || if active { theme().secondary_foreground } else { theme().foreground }),
        )
        .child(view().flex_1())
        .child(
            text(path)
                .text_size(px(11.5))
                .font_family("monospace")
                .text_color(move || theme().muted_foreground)
                .truncate(),
        )
}

fn modal_dialog(
    width: f32,
    height: f32,
    title: &'static str,
    close: impl Fn() + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> View {
    let close_rc = std::rc::Rc::new(close);
    let close_bg = close_rc.clone();
    let close_x = close_rc.clone();
    view()
        .absolute()
        .inset_0()
        .p(px(24.0))
        .items_center()
        .justify_center()
        .bg(hsla(0.0, 0.0, 0.0, 0.45))
        .on_press(move || close_bg())
        .child(
            view()
                .w(px(width))
                .h(px(height))
                .max_w_full()
                .max_h_full()
                .flex_col()
                .rounded(px(6.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .overflow_hidden()
                .on_press(|| {})
                .child(
                    view()
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(16.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(move || theme().border)
                        .child(text(title).text_size(px(15.0)).font_weight(FontWeight::MEDIUM))
                        .child(icon_button("close", "关闭", move || close_x())),
                )
                .child(
                    scroll()
                        .flex_1()
                        .min_h(px(0.0))
                        .child(view().flex_col().gap(px(10.0)).p(px(16.0)).child(body)),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .px(px(16.0))
                        .py(px(12.0))
                        .border_t_1()
                        .border_color(move || theme().border)
                        .child(footer),
                ),
        )
}

fn field_label(label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(move || theme().muted_foreground)
}

pub(super) fn project_panels(ctl: &Ctl) -> AnyElement {
    match ctl.model.with(|m| m.panel) {
        Panel::None => view().into_element(),
        Panel::NewProject => new_project_panel(ctl).into_element(),
        Panel::Compilers => compiler_panel(ctl).into_element(),
        Panel::Settings => settings_panel(ctl).into_element(),
        Panel::Substitute => substitute_panel(ctl).into_element(),
    }
}

fn new_project_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_close = ctl.clone();
    let c_create = ctl.clone();
    let c_pick = ctl.clone();
    let cats = Category::offered_on_host();
    let (category, np_name, np_dir, np_compiler) = model.with(|m| {
        (m.np_category, m.np_name.clone(), m.np_dir.clone(), m.np_compiler.clone())
    });
    let compilers = model.with(|m| m.compilers.compilers.clone());
    let allowed = category.compiler_types();
    let arches = category.arches();
    let show_arch = !(arches.len() == 1 && arches[0] == "native");
    let preview_path = PathBuf::from(&np_dir).join(if np_name.trim().is_empty() { "hello_c" } else { np_name.trim() });

    let mut body = view()
        .flex_col()
        .gap(px(10.0))
        .child(field_label("项目名称"))
        .child(
            text_field(np_name, "项目名称")
                .auto_focus(true)
                .on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.np_name = v);
                }),
        )
        .child(field_label("项目位置"))
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(
                    view().flex_1().child(
                        text_field(np_dir, "项目父目录").on_change(move |v: &str| {
                            let v = v.to_string();
                            model.update(|m| m.np_dir = v);
                        }),
                    ),
                )
                .child(btn("浏览", BtnKind::Tonal, move || c_pick.pick_new_project_dir())),
        )
        .child(
            text(format!("将创建到 {}", preview_path.display()))
                .text_size(px(11.5))
                .font_family("monospace")
                .text_color(move || theme().muted_foreground)
                .truncate(),
        )
        .child(field_label("类别"))
        .child(view().flex_row().flex_wrap().gap(px(6.0)).children(cats.into_iter().map(move |cat| {
            chip(cat.label(), category == cat, move || {
                model.update(|m| {
                    m.np_category = cat;
                    m.np_arch = cat.arches()[0].into();
                    let allowed = cat.compiler_types();
                    m.np_compiler = m
                        .compilers
                        .compilers
                        .iter()
                        .find(|c| allowed.contains(&c.kind))
                        .map(|c| format!("{}|{}", c.kind.id(), c.version))
                        .unwrap_or_default();
                });
            })
        })));

    if show_arch {
        body = body.child(field_label("架构")).child(
            view().flex_row().flex_wrap().gap(px(6.0)).children(arches.iter().map(move |a| {
                let a = a.to_string();
                let chosen = model.with(|m| m.np_arch == a);
                let a2 = a.clone();
                chip(a.clone(), chosen, move || {
                    let a = a2.clone();
                    model.update(|m| m.np_arch = a);
                })
            })),
        );
    }

    body = body
        .child(field_label("编译器（可稍后在构建设置中选择）"))
        .child(view().flex_col().gap(px(5.0)).children({
            let mut rows: Vec<AnyElement> = Vec::new();
            let matching: Vec<_> = compilers.into_iter().filter(|c| allowed.contains(&c.kind)).collect();
            if matching.is_empty() {
                rows.push(
                    text("还没有添加可用的编译器。可以先创建项目，再到“编译器”里手动添加。")
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground)
                        .into_element(),
                );
            }
            for c in matching {
                let key = format!("{}|{}", c.kind.id(), c.version);
                let chosen = np_compiler == key;
                rows.push(
                    compiler_row(c.display(), c.path.display().to_string(), chosen, move || {
                        let key = key.clone();
                        model.update(|m| m.np_compiler = key);
                    })
                    .into_element(),
                );
            }
            rows
        }));

    let footer = view()
        .flex_row()
        .gap(px(8.0))
        .child(btn("取消", BtnKind::Text, {
            let c = ctl.clone();
            move || c.model.update(|m| m.panel = Panel::None)
        }))
        .child(btn("创建", BtnKind::Filled, move || c_create.create_new_project()));

    modal_dialog(
        580.0,
        520.0,
        "新建项目",
        move || c_close.model.update(|m| m.panel = Panel::None),
        body,
        footer,
    )
}

fn compiler_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_close = ctl.clone();
    let c_add = ctl.clone();
    let c_pick = ctl.clone();
    let kind = model.with(|m| m.cm_kind);
    let list = model.with(|m| m.compilers.compilers.clone());
    let types: Vec<CompilerType> = crate::compilers::ALL_TYPES.into_iter().filter(|t| t.available_on_host()).collect();

    let body = view()
        .flex_col()
        .gap(px(10.0))
        .child(text("手动添加编译器，同一类型可以保存多个版本。").text_size(px(12.0)).text_color(move || theme().muted_foreground))
        .child(view().flex_col().gap(px(4.0)).children({
            let mut rows: Vec<AnyElement> = Vec::new();
            if list.is_empty() {
                rows.push(text("列表为空").text_size(px(12.0)).text_color(move || theme().muted_foreground).into_element());
            }
            for c in list {
                let c_del = ctl.clone();
                let k = c.kind;
                let v = c.version.clone();
                rows.push(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(4.0))
                        .bg(move || theme().card)
                        .border_1()
                        .border_color(move || theme().border)
                        .child(text(c.display()).text_size(px(12.5)).font_weight(FontWeight::MEDIUM))
                        .child(text(c.path.display().to_string()).text_size(px(11.5)).font_family("monospace").text_color(move || theme().muted_foreground).flex_1().truncate())
                        .child(btn("移除", BtnKind::Text, move || c_del.remove_compiler(k, v.clone())))
                        .into_element(),
                );
            }
            rows
        }))
        .child(field_label("类型"))
        .child(view().flex_row().flex_wrap().gap(px(6.0)).children(types.into_iter().map(move |t| {
            chip(t.label(), kind == t, move || model.update(|m| m.cm_kind = t))
        })))
        .child(field_label("编译器路径"))
        .child(
            view().flex_row().gap(px(6.0))
                .child(view().flex_1().child(text_field(model.with(|m| m.cm_path.clone()), "例如 /usr/bin/gcc").on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.cm_path = v);
                })))
                .child(btn("浏览", BtnKind::Tonal, move || c_pick.pick_compiler_path())),
        )
        .children(matches!(kind, CompilerType::LinuxCrossGcc | CompilerType::LinuxCrossClang).then(|| {
            view().flex_col().gap(px(4.0))
                .child(field_label("目标 Sysroot（可选）"))
                .child(text_field(model.with(|m| m.cm_sysroot.clone()), "例如 /opt/aarch64-sysroot").on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.cm_sysroot = v);
                }))
        }))
        .children((kind == CompilerType::ClangMsvc).then(|| {
            view().flex_col().gap(px(6.0))
                .child(field_label(r"MSVC 工具链路径（VC\Tools\MSVC\<version>）"))
                .child(text_field(model.with(|m| m.cm_msvc.clone()), r"C:\Program Files\Microsoft Visual Studio\...").on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.cm_msvc = v);
                }))
                .child(field_label("Windows SDK 路径"))
                .child(text_field(model.with(|m| m.cm_sdk.clone()), r"C:\Program Files (x86)\Windows Kits\10").on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.cm_sdk = v);
                }))
        }))
        .children((kind == CompilerType::ClangMingw).then(|| {
            view().flex_col().gap(px(4.0))
                .child(field_label("MinGW 根目录"))
                .child(text_field(model.with(|m| m.cm_mingw.clone()), r"例如 C:\msys64\mingw64").on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.cm_mingw = v);
                }))
        }))
        .children({
            let msg = model.with(|m| m.cm_message.clone());
            (!msg.is_empty()).then(|| text(msg).text_size(px(12.0)).text_color(move || theme().ring))
        });

    let footer = view()
        .flex_row()
        .gap(px(8.0))
        .child(btn("关闭", BtnKind::Text, {
            let c = ctl.clone();
            move || c.model.update(|m| m.panel = Panel::None)
        }))
        .child(btn("添加", BtnKind::Filled, move || c_add.add_compiler()));

    modal_dialog(
        680.0,
        620.0,
        "编译器",
        move || c_close.model.update(|m| m.panel = Panel::None),
        body,
        footer,
    )
}

fn settings_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_close = ctl.clone();
    let vb = model.with(|m| m.vb.clone());
    let Some(vb) = vb else {
        let footer = btn("关闭", BtnKind::Filled, {
            let c = ctl.clone();
            move || c.model.update(|m| m.panel = Panel::None)
        });
        return modal_dialog(
            420.0,
            180.0,
            "构建设置",
            move || c_close.model.update(|m| m.panel = Panel::None),
            text("请先打开一个 VoiletBuilder 工程").text_size(px(13.0)),
            footer,
        )
        .into_element();
    };
    let cfg = vb.active().clone();
    let kind = cfg.compiler_kind();
    let desc = kind.and_then(|k| buildsys::description(k).ok());
    let compilers = model.with(|m| m.compilers.compilers.clone());
    let allowed = vb.project.category.compiler_types();
    let configs = vb.configs.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    let active_name = cfg.name.clone();

    let mut specific: Vec<AnyElement> = Vec::new();
    if let (Some(kind), Some(desc)) = (kind, desc) {
        for opt in desc.options {
            if opt.project_arch {
                continue;
            }
            let current = option_value(&cfg, kind, &opt);
            let id = opt.id.clone();
            let label = opt.label.clone();
            match opt.kind.as_str() {
                "bool" => {
                    let on = matches!(current, toml::Value::Boolean(true));
                    let c = ctl.clone();
                    specific.push(
                        view().flex_row().items_center().justify_between()
                            .child(text(label).text_size(px(12.5)))
                            .child(chip(if on { "开" } else { "关" }, on, move || c.set_specific(id.clone(), toml::Value::Boolean(!on))))
                            .into_element(),
                    );
                }
                "choice" => {
                    let cur = match &current { toml::Value::String(s) => s.clone(), _ => String::new() };
                    let row = view().flex_col().gap(px(4.0)).child(text(label).text_size(px(12.0)).text_color(move || theme().muted_foreground));
                    let mut chips = view().flex_row().flex_wrap().gap(px(6.0));
                    for ch in opt.choices {
                        let c = ctl.clone();
                        let id = id.clone();
                        let value = ch.value.clone();
                        let active = cur == ch.value;
                        chips = chips.child(chip(ch.label, active, move || c.set_specific(id.clone(), toml::Value::String(value.clone()))));
                    }
                    specific.push(row.child(chips).into_element());
                }
                _ => {
                    let cur = match &current { toml::Value::String(s) => s.clone(), other => other.to_string() };
                    let c = ctl.clone();
                    specific.push(
                        view().flex_col().gap(px(4.0))
                            .child(text(label).text_size(px(12.0)).text_color(move || theme().muted_foreground))
                            .child(text_field(cur, "").on_change(move |v: &str| c.set_specific(id.clone(), toml::Value::String(v.to_string()))))
                            .into_element(),
                    );
                }
            }
        }
    }

    let common = cfg.common.clone();
    let body = view()
        .flex_col()
        .gap(px(8.0))
        .child(field_label("构建配置"))
        .child(view().flex_row().flex_wrap().gap(px(6.0)).children(configs.into_iter().map(move |name| {
            let c = ctl.clone();
            let active = name == active_name;
            let n2 = name.clone();
            chip(name, active, move || c.select_config(n2.clone()))
        })).child(btn("新建配置", BtnKind::Text, {
            let c = ctl.clone();
            move || c.add_config()
        })))
        .child(field_label("编译器"))
        .child(view().flex_col().gap(px(5.0)).children({
            let mut rows = Vec::new();
            for c in compilers.into_iter().filter(|c| allowed.contains(&c.kind)) {
                let chosen = cfg.compiler_type == c.kind.id() && cfg.compiler_version == c.version;
                let ctl2 = ctl.clone();
                let kind = c.kind;
                let version = c.version.clone();
                rows.push(
                    compiler_row(c.display(), c.path.display().to_string(), chosen, move || {
                        ctl2.bind_compiler(kind, version.clone());
                    })
                    .into_element(),
                );
            }
            if rows.is_empty() {
                rows.push(text("没有匹配的编译器，请先在编译器管理中添加。").text_size(px(12.0)).text_color(move || theme().muted_foreground).into_element());
            }
            rows
        }))
        .child(choice_row(ctl, "优化", "optimization", &common.optimization, &[("none", "无 -O0"), ("debug", "调试 -Og"), ("size", "体积 -Os"), ("fast", "速度 -O2"), ("faster", "更快 -O3")]))
        .child(
            view().flex_row().items_center().justify_between()
                .child(text("调试信息").text_size(px(12.5)))
                .child({
                    let c = ctl.clone();
                    let on = common.debug_info;
                    chip(if on { "开" } else { "关" }, on, move || c.set_common("debug_info", if on { "false".into() } else { "true".into() }))
                }),
        )
        .child(choice_row(ctl, "警告", "warnings", &common.warnings, &[("none", "无"), ("default", "默认"), ("all", "-Wall"), ("extra", "-Wall -Wextra"), ("error", "视为错误")]))
        .child(choice_row(ctl, "C 标准", "standard", &common.standard, &[("c89", "c89"), ("c99", "c99"), ("c11", "c11"), ("c17", "c17"), ("c23", "c23")]))
        .child(text_row(ctl, "头文件路径（逗号分隔）", "includes", common.includes.join(", ")))
        .child(text_row(ctl, "宏定义（逗号分隔）", "defines", common.defines.join(", ")))
        .child(text_row(ctl, "库路径（逗号分隔）", "lib_dirs", common.lib_dirs.join(", ")))
        .child(text_row(ctl, "库（逗号分隔）", "libs", common.libs.join(", ")))
        .child(text_row(ctl, "额外编译参数", "extra_flags", common.extra_flags.clone()))
        .child(text_row(ctl, "额外链接参数", "extra_link_flags", common.extra_link_flags.clone()))
        .child(
            view().pt(px(6.0)).border_t_1().border_color(move || theme().border)
                .child(text("编译器专用选项").text_size(px(13.0)).font_weight(FontWeight::MEDIUM)),
        )
        .children(specific);

    let footer = btn("关闭", BtnKind::Filled, {
        let c = ctl.clone();
        move || c.model.update(|m| m.panel = Panel::None)
    });

    modal_dialog(
        720.0,
        700.0,
        "构建设置",
        move || c_close.model.update(|m| m.panel = Panel::None),
        body,
        footer,
    )
    .into_element()
}

fn choice_row(ctl: &Ctl, label: &'static str, field: &'static str, current: &str, choices: &[(&'static str, &'static str)]) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(4.0))
        .child(field_label(label))
        .child(view().flex_row().flex_wrap().gap(px(6.0)).children(choices.iter().map(move |(v, l)| {
            let c = ctl.clone();
            let v = v.to_string();
            let active = current == v;
            chip(*l, active, move || c.set_common(field, v.clone()))
        })))
}

fn text_row(ctl: &Ctl, label: &'static str, field: &'static str, value: String) -> impl IntoElement {
    let c = ctl.clone();
    view()
        .flex_col()
        .gap(px(4.0))
        .child(field_label(label))
        .child(text_field(value, "").on_change(move |v: &str| c.set_common(field, v.to_string())))
}

fn substitute_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_close = ctl.clone();
    let (kind, version, then_run) = model.with(|m| {
        let cfg = m.vb.as_ref().map(|vb| vb.active().clone());
        (
            cfg.as_ref().and_then(|c| c.compiler_kind()),
            cfg.map(|c| c.compiler_version).unwrap_or_default(),
            m.substitute_then_run,
        )
    });
    let options = model.with(|m| m.compilers.compilers.clone());
    let body = view()
        .flex_col()
        .gap(px(8.0))
        .child(
            text(format!(
                "当前构建配置依赖 {} {}，但它在本地编译器列表中不存在。请选择一个替代编译器：",
                kind.map(|k| k.label()).unwrap_or("未指定"),
                version
            ))
            .text_size(px(12.5))
            .text_color(move || theme().muted_foreground),
        )
        .children(options.into_iter().map(move |c| {
            let ctl2 = ctl.clone();
            let k = c.kind;
            let v = c.version.clone();
            compiler_row(c.display(), c.path.display().to_string(), false, move || {
                ctl2.bind_compiler(k, v.clone());
                ctl2.model.update(|m| m.panel = Panel::None);
                ctl2.build_vb(then_run, false);
            })
        }));
    let footer = btn("取消", BtnKind::Text, {
        let c = ctl.clone();
        move || c.model.update(|m| m.panel = Panel::None)
    });
    modal_dialog(
        520.0,
        380.0,
        "找不到绑定的编译器",
        move || c_close.model.update(|m| m.panel = Panel::None),
        body,
        footer,
    )
}

impl Ctl {
    pub(super) fn confirm_virt_dialog(&self, d: &IdeDialog, name: &str) {
        let folder = self.model.with(|m| m.selected_folder.clone());
        let stored = self.model.with(|m| m.selected_stored.clone());
        match d.kind {
            DialogKind::NewVirtFolder => {
                let parent = folder.clone().unwrap_or_default();
                // If a folder is selected, create inside it; otherwise at the root.
                let parent = if d.target.is_some() { parent } else { String::new() };
                self.model.update(|m| {
                    if let Some(vb) = m.vb.as_mut() {
                        match vb.add_folder(&parent, name) {
                            Ok(id) => m.selected_folder = Some(id),
                            Err(e) => m.status = format!("{e:#}"),
                        }
                    }
                });
            }
            DialogKind::RenameVirtFolder => {
                if let Some(id) = folder {
                    self.model.update(|m| {
                        if let Some(vb) = m.vb.as_mut() {
                            match vb.rename_folder(&id, name) {
                                Ok(new_id) => m.selected_folder = Some(new_id),
                                Err(e) => m.status = format!("{e:#}"),
                            }
                        }
                    });
                }
            }
            DialogKind::DeleteVirtFolder => {
                if let Some(id) = folder {
                    self.model.update(|m| {
                        if let Some(vb) = m.vb.as_mut() {
                            if let Err(e) = vb.delete_folder(&id) {
                                m.status = format!("{e:#}");
                            }
                        }
                        m.selected_folder = None;
                    });
                }
            }
            DialogKind::RemoveVirtFile => {
                if let (Some(folder), Some(stored)) = (folder, stored) {
                    self.model.update(|m| {
                        if let Some(vb) = m.vb.as_mut() {
                            let _ = vb.remove_file(&folder, &stored);
                        }
                    });
                }
            }
            _ => {}
        }
        self.save_vb();
    }
}
