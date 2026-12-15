## 看看掌机里装的是什么

硬件检测把掌机报告给系统的信息分页列出来：

- **系统**：板卡型号和设备树名称、芯片、SARADC 读数，以及质子 OS、Debian 和内核版本。
- **处理器与内存**：每种核心、当前频率、频率范围和硬件上限、调频档位、内存和温度，每秒刷新。如果板子的频率被压在芯片能跑的频率以下，这里能看出来。
- **显卡与屏幕**：OpenGL ES 驱动（Panfrost 还是厂商驱动）、版本和上限、显卡频率、Vulkan 设备，以及屏幕分辨率、刷新率和背光。
- **按键测试**：按下每个按键、推动两个摇杆、扣扳机，或者按音量、电源和 FN 键，对应的位置都会亮。按 A 进入专门的测试，这时按键只亮灯、不做别的事；按 Y 试试震动马达。
- **存储与外设**：eMMC 和 TF 卡及剩余空间、电池和充电器、声卡，以及按 ID 识别出的 Wi-Fi 和蓝牙芯片。

## 分享报告

按 **X** 把完整报告存成 JSON 和一份简短文本，可以直接贴进问题反馈或论坛帖子。文件放在主目录的 **Gizlet HW Info** 文件夹里，电脑上的 Gizlet 启动器可以把它拷出来。

报告里不会有 MAC 或 IP 地址、Wi-Fi 名称、序列号和存储卡 ID。

## 小提示

- 显示 N/A，说明这台掌机的系统不允许应用读取这一项。
- 没碰摇杆时数值离 0 很远，说明摇杆有漂移。
- 按 **Select** 切换中文和英文。

## 致谢

使用 [raylib](https://www.raylib.com/)、[rayui](https://github.com/gizlet/rayui) 和 [gizlet-device-input](https://github.com/gizlet/device-input) 制作。源代码：[github.com/gizlet/hw-info](https://github.com/gizlet/hw-info)（MIT）。
