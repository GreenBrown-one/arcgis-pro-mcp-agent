// Build using the Windows .NET Framework C# compiler. No SDK or service installation.
using Microsoft.Win32;
using System;
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;

internal static class Launch {
    [STAThread]
    static int Main(string[] args) {
        bool check = args.Length == 1 && args[0] == "--self-test";
        try {
            string root;
            using (var local = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (var key = local.OpenSubKey(@"SOFTWARE\ESRI\ArcGISPro")) {
                root = key == null ? null : key.GetValue("InstallDir") as string;
            }
            if (String.IsNullOrWhiteSpace(root)) {
                root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"ArcGIS\Pro");
            }
            var home = AppDomain.CurrentDomain.BaseDirectory;
            var python = Path.Combine(root, @"bin\Python\envs\arcgispro-py3\python.exe");
            var script = Path.Combine(home, @"app\desktop.py");
            if (!File.Exists(script)) throw new Exception("请先将 ZIP 完整解压，保留 app 目录。");
            if (!File.Exists(python)) throw new Exception("未找到 ArcGIS Pro 3.7 的默认 Python 环境。请检查 Pro 安装与许可。");
            var info = new ProcessStartInfo(python, "-I -B -X utf8 \"" + script + "\"" + (check ? " --self-test" : ""));
            info.UseShellExecute = false;
            info.CreateNoWindow = true;
            info.WorkingDirectory = root;
            using (var proc = Process.Start(info)) {
                proc.WaitForExit();
                if (proc.ExitCode != 0) throw new Exception("工作台启动或运行失败。请检查解压内容、ArcGIS Pro 3.7、ArcPy 和 Tk。");
            }
            return 0;
        } catch (Exception e) {
            if (!check) MessageBox.Show(e.Message, "ArcGIS 成果工作台", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            return 1;
        }
    }
}
