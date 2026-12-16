// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared Bluetooth cards and off-thread settings broker interaction.
use crate::{Scene, Widget};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::{
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

enum Command {
    Visible(bool),
    Action(String),
    Exit,
}
pub struct BluetoothPanel {
    commands: mpsc::Sender<Command>,
    updates: mpsc::Receiver<Value>,
    worker: Option<thread::JoinHandle<()>>,
    pub state: Value,
    visible: bool,
}

impl BluetoothPanel {
    pub fn new(
        client: &'static str,
        exchange: impl Fn(Value) -> Result<Value> + Send + 'static,
    ) -> Self {
        let (commands, input) = mpsc::channel();
        let (output, updates) = mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut open, mut page) = (false, 0usize);
            let mut last = Value::Null;
            let mut error = String::new();
            loop {
                let cmd = if open {
                    input.recv_timeout(Duration::from_millis(750))
                } else {
                    input.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                match cmd {
                    Ok(Command::Visible(false))
                    | Ok(Command::Exit)
                    | Err(RecvTimeoutError::Disconnected) => {
                        if open {
                            if let Err(e) = exchange(json!({"op":"close","client":client})) {
                                eprintln!("Bluetooth panel release failed: {e}");
                            }
                        }
                        if !matches!(cmd, Ok(Command::Visible(false))) {
                            break;
                        }
                        open = false;
                        page = 0;
                        last = Value::Null;
                        error.clear();
                        continue;
                    }
                    Ok(Command::Visible(true)) => open = true,
                    Ok(Command::Action(action)) if open => {
                        let (op, id) = action.split_once(':').unwrap_or((&action, ""));
                        error.clear();
                        match op {
                            "prev" => page = page.saturating_sub(1),
                            "next" => page += 1,
                            _ => {
                                if let Err(e) = exchange(json!({"op":op,"id":id,"client":client})) {
                                    error = e.to_string();
                                }
                            }
                        }
                    }
                    Ok(Command::Action(_)) => continue,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let mut state = exchange(json!({"op":"state","page":page,"client":client}))
                    .unwrap_or_else(|e| json!({"error":e.to_string()}));
                if !error.is_empty() {
                    state["error"] = json!(error);
                }
                page = state["page"].as_u64().unwrap_or(0) as usize;
                if state != last {
                    last = state.clone();
                    if output.send(state).is_err() {
                        break;
                    }
                }
            }
        });
        Self {
            commands,
            updates,
            worker: Some(worker),
            state: Value::Null,
            visible: false,
        }
    }
    pub fn update(&mut self, visible: bool) -> Result<bool> {
        if visible != self.visible {
            self.commands
                .send(Command::Visible(visible))
                .map_err(|_| anyhow!("Bluetooth worker stopped"))?;
            self.visible = visible;
            self.state = Value::Null;
        }
        let mut changed = false;
        for state in self.updates.try_iter() {
            if visible {
                let pending = self.state["forget_device"].take();
                self.state = state;
                if !pending.is_null()
                    && self.state["prompt"].is_null()
                    && self.state["devices"].as_array().is_some_and(|list| {
                        list.iter()
                            .any(|d| d["id"] == pending["id"] && d["paired"] == true)
                    })
                {
                    self.state["forget_device"] = pending;
                }
                changed = true;
            }
        }
        Ok(changed)
    }
    pub fn cancel_prompt(&mut self) -> Result<()> {
        if let Some(token) = self.state["prompt"]["token"].as_str() {
            self.action(&format!("reject:{token}"))?;
        } else if !self.state["forget_device"].is_null() {
            self.state["forget_device"] = Value::Null;
        }
        Ok(())
    }

    pub fn action(&mut self, action: &str) -> Result<()> {
        if let Some(id) = action.strip_prefix("forget:") {
            if !modal(&self.state)
                && let Some(device) = self.state["devices"]
                    .as_array()
                    .and_then(|list| list.iter().find(|d| d["id"] == id && d["paired"] == true))
            {
                self.state["forget_device"] = json!({"id":id,"name":device["name"]});
            }
            return Ok(());
        }
        if action == "cancel" {
            return self.cancel_prompt();
        }
        let request = if action == "confirm" {
            let Some(id) = self.state["forget_device"]["id"].as_str() else {
                return Ok(());
            };
            let op = format!("forget:{id}");
            self.state["forget_device"] = Value::Null;
            op
        } else {
            action.to_owned()
        };
        self.commands
            .send(Command::Action(request))
            .map_err(|_| anyhow!("Bluetooth worker stopped"))
    }
}
impl Drop for BluetoothPanel {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Exit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn modal(v: &Value) -> bool {
    v["prompt"]["token"].is_string() || !v["forget_device"].is_null()
}

pub fn cards(s: &mut Scene, parent: &str, rect: [f32; 4], v: &Value) {
    let [x, y, w, h] = rect;
    let body = "bt-cards";
    if !v["forget_device"].is_null() {
        let name = v["forget_device"]["name"].as_str().unwrap_or("此设备");
        crate::controls::confirmation(
            s,
            parent,
            [x + 12., y + 50., w - 24., 236.],
            &format!("忘记“{}”？", name.chars().take(16).collect::<String>()),
            "重新使用此设备需要再次配对。",
            ("bt:cancel", "取消"),
            ("bt:confirm", "忘记设备"),
        );
        return;
    }
    s.push(Widget::card(body, [x, y, w, h], "tile.surface").parent(parent));
    let button =
        |s: &mut Scene, id: &str, parent: &str, rect, label: &str, op: &str, enabled: bool| {
            s.push(
                Widget::button(id, rect, label, &format!("bt:{op}"), "button.secondary")
                    .parent(parent)
                    .enabled(enabled),
            );
        };
    let text = |s: &mut Scene, id: &str, parent: &str, rect, value: &str, style: &str| {
        s.push(Widget::text(id, rect, value, style).parent(parent));
    };
    let powered = v["powered"].as_bool();
    let scanning = v["scanning"] == true;
    let idle = v["busy"] != true;
    text(
        s,
        "bt-title",
        body,
        [16., 8., w - 310., 52.],
        "蓝牙设备",
        "taskbar.heading",
    );
    button(
        s,
        "bt-power",
        body,
        [w - 298., 8., 136., 52.],
        if powered == Some(true) {
            "关闭蓝牙"
        } else {
            "开启蓝牙"
        },
        if powered == Some(true) { "off" } else { "on" },
        !modal(v) && powered.is_some() && idle,
    );
    button(
        s,
        "bt-scan",
        body,
        [w - 152., 8., 136., 52.],
        if scanning {
            "停止扫描"
        } else {
            "扫描附近"
        },
        if scanning { "stop" } else { "scan" },
        !modal(v) && powered == Some(true) && (idle || scanning),
    );
    let prompt = &v["prompt"];
    if !prompt.is_null() {
        let code = prompt["code"].as_str().unwrap_or("");
        let confirm = prompt["token"].as_str();
        let label = if confirm.is_none() {
            format!("请在外设输入 {code}")
        } else if code.is_empty() {
            "允许所选设备配对？".into()
        } else {
            format!("请核对配对码 {code}")
        };
        text(
            s,
            "bt-prompt",
            body,
            [16., 74., w - 32., 48.],
            &label,
            "taskbar.heading",
        );
        if let Some(token) = confirm {
            button(
                s,
                "bt-accept",
                body,
                [16., 148., 180., 54.],
                "确认配对",
                &format!("accept:{token}"),
                true,
            );
            button(
                s,
                "bt-reject",
                body,
                [212., 148., 180., 54.],
                "拒绝",
                &format!("reject:{token}"),
                true,
            );
        }
        return;
    }
    let rows = v["devices"].as_array();
    for (i, d) in rows.into_iter().flatten().enumerate() {
        let Some(key) = d["id"].as_str() else {
            continue;
        };
        let card = format!("bt-device-{key}");
        s.push(
            Widget::card(
                &card,
                [12., 70. + i as f32 * 113., w - 24., 106.],
                "tile.surface",
            )
            .parent(body),
        );
        let icon = match d["kind"].as_str() {
            Some("audio") => "audio-headphones",
            Some("keyboard") => "input-keyboard",
            Some("mouse") => "input-mouse",
            Some("controller") => "xr-controllers-symbolic",
            _ => "xr-bluetooth-symbolic",
        };
        s.push(
            Widget::icon(
                &format!("{card}-icon"),
                [10., 10., 40., 40.],
                icon,
                "text.primary",
            )
            .parent(&card),
        );
        let name = d["name"].as_str().unwrap_or("");
        text(
            s,
            &format!("{card}-name"),
            &card,
            [60., 4., w - 222., 40.],
            &name.chars().take(20).collect::<String>(),
            "text.primary",
        );
        let connected = d["connected"] == true;
        let paired = d["paired"] == true;
        let mut status = if connected {
            "已连接"
        } else if paired {
            "已配对"
        } else {
            "附近设备"
        }
        .to_owned();
        if let Some(level) = d["battery"].as_u64() {
            status += &format!(" · {level}%");
        }
        if let Some(rssi) = d["rssi"].as_i64() {
            status += &format!(" · {rssi} dBm");
        }
        text(
            s,
            &format!("{card}-status"),
            &card,
            [10., 49., w - 355., 26.],
            &status,
            "text.secondary",
        );
        text(
            s,
            &format!("{card}-address"),
            &card,
            [10., 76., w - 355., 25.],
            d["address"].as_str().unwrap_or(""),
            "text.secondary",
        );
        let (op, label) = if connected {
            ("disconnect", "断开")
        } else if paired {
            ("connect", "连接")
        } else {
            ("pair", "配对")
        };
        let mut offset = w - 136.;
        for (action, title, show) in [
            (op, label, true),
            ("forget", "忘记", paired),
            ("trust", "信任", paired && d["trusted"] != true),
        ] {
            if show {
                button(
                    s,
                    &format!("{card}-{action}"),
                    &card,
                    [offset, 48., 86., 52.],
                    title,
                    &format!("{action}:{key}"),
                    idle && powered == Some(true),
                );
                offset -= 94.;
            }
        }
    }
    let page = v["page"].as_u64().unwrap_or(0);
    let total = v["total"].as_u64().unwrap_or(0);
    let error = v["error"].as_str().unwrap_or("");
    let status = if !error.is_empty() {
        error.to_string()
    } else if !idle {
        "正在处理设备请求…".into()
    } else if scanning {
        "正在扫描附近设备…".into()
    } else if powered.is_none() {
        "正在读取蓝牙适配器…".into()
    } else if powered == Some(false) {
        "蓝牙已关闭".into()
    } else if total == 0 {
        "暂无设备，可扫描附近设备".into()
    } else {
        format!("{} 个设备 · {}/{}", total, page + 1, total.div_ceil(2))
    };
    text(
        s,
        "bt-status",
        body,
        [16., h - 61., w - 316., 52.],
        &status,
        "text.secondary",
    );
    if total > 2 {
        button(
            s,
            "bt-prev",
            body,
            [w - 304., h - 62., 140., 52.],
            "上一页",
            "prev",
            page > 0,
        );
        button(
            s,
            "bt-next",
            body,
            [w - 152., h - 62., 140., 52.],
            "下一页",
            "next",
            (page + 1) * 2 < total,
        );
    }
}
