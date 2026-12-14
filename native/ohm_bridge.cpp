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

    float read_sensor(HardwareType type, SensorType sensor_type, const wchar_t* preferred_name,
                      bool fallback_to_max) {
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
        if (result > 0.0f) return result;
        return fallback_to_max ? max_value : -1.0f;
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

    bool is_gpu(HardwareType type) {
        return type == HardwareType::GpuNvidia || type == HardwareType::GpuAmd ||
               type == HardwareType::GpuIntel;
    }

    float read_gpu_sensor(SensorType sensor_type, const wchar_t* preferred_name) {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float result = -1.0f;
        float max_value = -1.0f;
        String^ preferred = gcnew String(preferred_name);
        bool has_preferred = preferred->Length > 0;
        try {
            for each (IHardware^ hw in computer->Hardware) {
                if (!is_gpu(hw->HardwareType)) continue;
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

    float read_gpu_sensor_containing(SensorType sensor_type, const wchar_t* substring,
                                     bool fallback_any) {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float result = -1.0f;
        float max_value = -1.0f;
        String^ needle = (gcnew String(substring))->ToLowerInvariant();
        try {
            for each (IHardware^ hw in computer->Hardware) {
                if (!is_gpu(hw->HardwareType)) continue;
                for each (ISensor^ sensor in hw->Sensors) {
                    if (sensor->SensorType != sensor_type) continue;
                    if (!sensor->Value.HasValue) continue;
                    float v = static_cast<float>(sensor->Value.Value);
                    if (v > max_value) max_value = v;
                    if (sensor->Name->ToLowerInvariant()->Contains(needle) && v > result) {
                        result = v;
                    }
                }
            }
        } catch (System::Exception^) {
            return -1.0f;
        }
        if (result > 0.0f) return result;
        return fallback_any ? max_value : -1.0f;
    }

    float read_memory_temperature() {
        if (!g_initialized) return -1.0f;
        Computer^ computer = (Computer^)g_computer;
        if (computer == nullptr) return -1.0f;
        float result = -1.0f;
        try {
            for each (IHardware^ hw in computer->Hardware) {
                if (hw->HardwareType != HardwareType::Motherboard) continue;
                for each (ISensor^ sensor in hw->Sensors) {
                    if (sensor->SensorType != SensorType::Temperature) continue;
                    if (!sensor->Value.HasValue) continue;
                    if (!sensor->Name->ToLowerInvariant()->Contains(L"dimm")) continue;
                    float v = static_cast<float>(sensor->Value.Value);
                    if (v > result) result = v;
                }
            }
        } catch (System::Exception^) {
            return -1.0f;
        }
        return result;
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
    float v = read_sensor(HardwareType::Cpu, SensorType::Power, L"CPU Package", true);
    if (v > 0) return v;
    v = read_sensor(HardwareType::Cpu, SensorType::Power, L"Package", true);
    if (v > 0) return v;
    return read_sensor(HardwareType::Cpu, SensorType::Power, L"", true);
}

__declspec(dllexport) float ohm_cpu_core_voltage() {
    float v = read_sensor(HardwareType::Cpu, SensorType::Voltage, L"CPU Core", false);
    if (v > 0) return v;
    v = read_sensor(HardwareType::Cpu, SensorType::Voltage, L"CPU Core Voltage", false);
    if (v > 0) return v;
    return -1.0f;
}

__declspec(dllexport) float ohm_cpu_fan_rpm() {
    return read_cpu_fan();
}

__declspec(dllexport) int ohm_cpu_core_clocks(float* buffer, int capacity) {
    if (!g_initialized || buffer == nullptr || capacity <= 0) return -1;
    Computer^ computer = (Computer^)g_computer;
    if (computer == nullptr) return -1;
    int count = 0;
    try {
        for each (IHardware^ hw in computer->Hardware) {
            if (hw->HardwareType != HardwareType::Cpu) continue;
            for each (ISensor^ sensor in hw->Sensors) {
                if (sensor->SensorType != SensorType::Clock) continue;
                if (!sensor->Name->StartsWith(L"CPU Core #")) continue;
                if (!sensor->Value.HasValue) continue;
                float v = static_cast<float>(sensor->Value.Value);
                if (v <= 0.0f) continue;
                if (count >= capacity) return count;
                buffer[count++] = v;
            }
        }
    } catch (System::Exception^) {
        return -1;
    }
    return count;
}

__declspec(dllexport) int ohm_cpu_core_temperatures(float* buffer, int capacity) {
    if (!g_initialized || buffer == nullptr || capacity <= 0) return -1;
    Computer^ computer = (Computer^)g_computer;
    if (computer == nullptr) return -1;
    int count = 0;
    try {
        for each (IHardware^ hw in computer->Hardware) {
            if (hw->HardwareType != HardwareType::Cpu) continue;
            for each (ISensor^ sensor in hw->Sensors) {
                if (sensor->SensorType != SensorType::Temperature) continue;
                if (!sensor->Name->StartsWith(L"CPU Core #")) continue;
                if (!sensor->Value.HasValue) continue;
                float v = static_cast<float>(sensor->Value.Value);
                if (v <= 0.0f) continue;
                if (count >= capacity) return count;
                buffer[count++] = v;
            }
        }
    } catch (System::Exception^) {
        return -1;
    }
    return count;
}

__declspec(dllexport) int ohm_gpu_name(wchar_t* buffer, int capacity) {
    if (!g_initialized || buffer == nullptr || capacity <= 0) return -1;
    Computer^ computer = (Computer^)g_computer;
    if (computer == nullptr) return -1;
    try {
        for each (IHardware^ hw in computer->Hardware) {
            if (!is_gpu(hw->HardwareType)) continue;
            String^ name = hw->Name;
            int length = System::Math::Min(name->Length, capacity - 1);
            for (int i = 0; i < length; i++) buffer[i] = name[i];
            buffer[length] = 0;
            return length;
        }
    } catch (System::Exception^) {
        return -1;
    }
    return -1;
}

__declspec(dllexport) float ohm_gpu_hotspot_temperature() {
    float v = read_gpu_sensor(SensorType::Temperature, L"GPU Hot Spot");
    if (v > 0) return v;
    v = read_gpu_sensor_containing(SensorType::Temperature, L"hot spot", false);
    if (v > 0) return v;
    return read_gpu_sensor_containing(SensorType::Temperature, L"hotspot", false);
}

__declspec(dllexport) float ohm_gpu_core_clock_mhz() {
    return read_gpu_sensor_containing(SensorType::Clock, L"core", false);
}

__declspec(dllexport) float ohm_gpu_memory_clock_mhz() {
    return read_gpu_sensor_containing(SensorType::Clock, L"memory", false);
}

__declspec(dllexport) float ohm_gpu_power() {
    float v = read_gpu_sensor(SensorType::Power, L"GPU Package");
    if (v > 0) return v;
    v = read_gpu_sensor(SensorType::Power, L"GPU Power");
    if (v > 0) return v;
    return read_gpu_sensor(SensorType::Power, L"");
}

__declspec(dllexport) float ohm_gpu_fan_rpm() {
    return read_gpu_sensor_containing(SensorType::Fan, L"fan", true);
}

__declspec(dllexport) float ohm_gpu_vram_used_mb() {
    float v = read_gpu_sensor_containing(SensorType::SmallData, L"memory used", false);
    if (v > 0) return v;
    return read_gpu_sensor_containing(SensorType::Data, L"memory used", false);
}

__declspec(dllexport) float ohm_gpu_vram_total_mb() {
    float v = read_gpu_sensor_containing(SensorType::SmallData, L"memory total", false);
    if (v > 0) return v;
    return read_gpu_sensor_containing(SensorType::Data, L"memory total", false);
}

__declspec(dllexport) float ohm_gpu_vram_temperature() {
    return read_gpu_sensor_containing(SensorType::Temperature, L"memory", false);
}

__declspec(dllexport) float ohm_memory_temperature() {
    return read_memory_temperature();
}

} // extern "C"
