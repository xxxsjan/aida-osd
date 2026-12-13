// C++/CLI bridge: exports plain C API for Rust.
// References LibreHardwareMonitorLib.dll to read CPU/GPU/motherboard temps.
#using "LibreHardwareMonitorLib.dll"

#include <cstddef>
#include <vcclr.h>

using namespace System;
using namespace LibreHardwareMonitor::Hardware;

public ref class OhmUpdateVisitor : public IVisitor {
public:
    virtual void VisitComputer(IComputer^ c) { c->Traverse(this); }
    virtual void VisitHardware(IHardware^ h) {
        h->Update();
        for each (IHardware^ sub in h->SubHardware) sub->Accept(this);
    }
    virtual void VisitSensor(ISensor^) {}
    virtual void VisitParameter(IParameter^) {}
};

namespace {
    gcroot<Computer^> g_computer;
    gcroot<OhmUpdateVisitor^> g_visitor;
    bool g_initialized = false;

    float read_temperature(HardwareType type, const wchar_t* preferred_name) {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float result = -1.0f;
        float max_value = -1.0f;
        String^ preferred = gcnew String(preferred_name);
        bool has_preferred = preferred->Length > 0;
        try {
            for each (IHardware^ hw in computer->Hardware) {
                if (hw->HardwareType != type) continue;
                for each (ISensor^ sensor in hw->Sensors) {
                    if (sensor->SensorType != SensorType::Temperature) continue;
                    if (!sensor->Value.HasValue) continue;
                    float v = static_cast<float>(sensor->Value.Value);
                    if (v > max_value) max_value = v;
                    if (!has_preferred || sensor->Name == preferred) {
                        if (v > result) result = v;
                    }
                }
            }
        } catch (System::Exception^) {
            return -1.0f;
        }
        return result > 0.0f ? result : max_value;
    }

    float read_sensor(HardwareType type, SensorType sensor_type, const wchar_t* preferred_name) {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float result = -1.0f;
        float max_value = -1.0f;
        String^ preferred = gcnew String(preferred_name);
        bool has_preferred = preferred->Length > 0;
        try {
            for each (IHardware^ hw in computer->Hardware) {
                if (hw->HardwareType != type) continue;
                for each (ISensor^ sensor in hw->Sensors) {
                    if (sensor->SensorType != sensor_type) continue;
                    if (!sensor->Value.HasValue) continue;
                    float v = static_cast<float>(sensor->Value.Value);
                    if (v > max_value) max_value = v;
                    if (!has_preferred || sensor->Name == preferred) {
                        if (v > result) result = v;
                    }
                }
            }
        } catch (System::Exception^) {
            return -1.0f;
        }
        return result > 0.0f ? result : max_value;
    }

    float read_cpu_fan() {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float preferred = -1.0f;
        float fallback = -1.0f;
        try {
            for (int pass = 0; pass < 2; pass++) {
                HardwareType type = pass == 0 ? HardwareType::Cpu : HardwareType::Motherboard;
                for each (IHardware^ hw in computer->Hardware) {
                    if (hw->HardwareType != type) continue;
                    for each (ISensor^ sensor in hw->Sensors) {
                        if (sensor->SensorType != SensorType::Fan) continue;
                        if (!sensor->Value.HasValue) continue;
                        float v = static_cast<float>(sensor->Value.Value);
                        if (v > fallback) fallback = v;
                        if (sensor->Name->ToLowerInvariant()->Contains(L"cpu") && v > preferred) {
                            preferred = v;
                        }
                    }
                }
            }
        } catch (System::Exception^) {
            return -1.0f;
        }
        return preferred > 0.0f ? preferred : fallback;
    }
}

extern "C" {

__declspec(dllexport) int ohm_init() {
    if (g_initialized) return 0;
    try {
        g_visitor = gcnew OhmUpdateVisitor();
        Computer^ computer = gcnew Computer();
        computer->IsCpuEnabled = true;
        computer->IsGpuEnabled = true;
        computer->IsMotherboardEnabled = true;
        computer->Open();
        g_computer = computer;
        g_initialized = true;
        return 0;
    } catch (System::Exception^) {
        return -1;
    }
}

__declspec(dllexport) void ohm_close() {
    Computer^ computer = (Computer^)g_computer;
    if (computer != nullptr) {
        computer->Close();
    }
    g_computer = nullptr;
    g_visitor = nullptr;
    g_initialized = false;
}

__declspec(dllexport) int ohm_is_initialized() {
    return g_initialized ? 1 : 0;
}

__declspec(dllexport) int ohm_update() {
    if (!g_initialized) return -1;
    Computer^ computer = (Computer^)g_computer;
    OhmUpdateVisitor^ visitor = (OhmUpdateVisitor^)g_visitor;
    try {
        computer->Accept(visitor);
        return 0;
    } catch (System::Exception^) {
        return -1;
    }
}

__declspec(dllexport) float ohm_cpu_temperature() {
    float v = read_temperature(HardwareType::Cpu, L"CPU Package");
    if (v > 0) return v;
    v = read_temperature(HardwareType::Cpu, L"Core Average");
    if (v > 0) return v;
    return read_temperature(HardwareType::Cpu, L"");
}

__declspec(dllexport) float ohm_gpu_temperature() {
    float v = read_temperature(HardwareType::GpuNvidia, L"GPU Core");
    if (v > 0) return v;
    v = read_temperature(HardwareType::GpuAmd, L"GPU Core");
    if (v > 0) return v;
    return read_temperature(HardwareType::GpuIntel, L"GPU Core");
}

__declspec(dllexport) float ohm_mainboard_temperature() {
    return read_temperature(HardwareType::Motherboard, L"System");
}

__declspec(dllexport) float ohm_cpu_power() {
    float v = read_sensor(HardwareType::Cpu, SensorType::Power, L"CPU Package");
    if (v > 0) return v;
    v = read_sensor(HardwareType::Cpu, SensorType::Power, L"Package");
    if (v > 0) return v;
    return read_sensor(HardwareType::Cpu, SensorType::Power, L"");
}

__declspec(dllexport) float ohm_cpu_voltage() {
    float v = read_sensor(HardwareType::Cpu, SensorType::Voltage, L"CPU Core");
    if (v > 0) return v;
    v = read_sensor(HardwareType::Cpu, SensorType::Voltage, L"Core VID");
    if (v > 0) return v;
    return read_sensor(HardwareType::Cpu, SensorType::Voltage, L"");
}

__declspec(dllexport) float ohm_cpu_fan_rpm() {
    return read_cpu_fan();
}

} // extern "C"
