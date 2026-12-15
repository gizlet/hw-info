//! Simplified Chinese and English.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// `GIZLET_LANG` (`zh-CN`, `en`, …); Chinese unless it asks for English.
    pub fn detect() -> Lang {
        match std::env::var("GIZLET_LANG") {
            Ok(v) if v.to_lowercase().starts_with("en") => Lang::En,
            Ok(v) if v.to_lowercase().starts_with("zh") => Lang::Zh,
            Ok(_) => Lang::En,
            Err(_) => Lang::Zh,
        }
    }

    pub fn toggle(self) -> Lang {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }

    pub fn pick<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }
}

/// Chinese strings the interface draws, so rayui can rasterize the glyphs
/// before the first frame.
pub const SEED: &str = "硬件检测系统板卡处理器与内存显卡屏幕按键测试存储外设型号兼容芯片版本内核架构启动参数采样核心频率当前最高最低硬件上限调频档位可用总共交换温度负载开机时长驱动纹理多重扩展支持分辨率刷新率背光连接输入设备震动摇杆扳机电量电压电流状态健康设计容量充放未插网卡蓝牙声卡挂载剩余可移除导出报告已保存失败退出切换滚动长按开始结束只做显示无此项不适用没有找到右左上下软件渲染正在读取秒分钟时天兆赫摄氏度毫安伏是否×·—：（）%";
