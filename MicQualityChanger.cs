using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Media;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;
using Microsoft.Win32;

namespace MicQualityChanger
{
    public class SoundEntry
    {
        public string Name;
        public string FilePath;
    }

    public class MainForm : Form
    {
        private const string EqApoConfigDir = @"C:\Program Files\EqualizerAPO\config";
        private const string MainConfigPath = @"C:\Program Files\EqualizerAPO\config\config.txt";
        private const string MicFxPath = @"C:\Program Files\EqualizerAPO\config\mic_fx.txt";
        private const string DeviceSelectorPath = @"C:\Program Files\EqualizerAPO\DeviceSelector.exe";
        private const string LegacyConfiguratorPath = @"C:\Program Files\EqualizerAPO\Configurator.exe";
        private const string MicDeviceLine = "Device: Microphone picun G2 {eee678f9-d037-45a8-81e5-0c970d74d3c1}";
        private const string MicRegPath = @"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture\{eee678f9-d037-45a8-81e5-0c970d74d3c1}\FxProperties";

        [DllImport("winmm.dll", EntryPoint = "mciSendStringA", CharSet = CharSet.Ansi)]
        private static extern int mciSendString(string lpstrCommand, StringBuilder lpstrReturnString, int uReturnLength, IntPtr hwndCallback);

        // Navigation
        private Button btnTabMic;
        private Button btnTabSoundboard;
        private Panel pnlMicTab;
        private Panel pnlSoundboardTab;

        // Mic Tab Controls
        private Label lblHookStatus;
        private Button btnHookMic;
        private Label lblCurrentMode;
        private Button btnRecordTest;
        private Button btnReplayTest;
        private bool isRecording = false;
        private readonly string testWavPath = Path.Combine(Path.GetTempPath(), "mic_quality_test.wav");
        private SoundPlayer activePlayer;

        private TrackBar tbPreamp;
        private TrackBar tbLowCut;
        private TrackBar tbHighCut;
        private Label lblPreampVal;
        private Label lblLowCutVal;
        private Label lblHighCutVal;

        // Soundboard Tab Controls
        private FlowLayoutPanel flpSounds;
        private TrackBar tbSbVolume;
        private Label lblSbVolumeVal;
        private Label lblSbStatus;
        private readonly List<SoundEntry> soundEntries = new List<SoundEntry>();
        private readonly string sbDataDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "MicQualityChanger");
        private string SbConfigFile { get { return Path.Combine(sbDataDir, "soundboard.txt"); } }

        public MainForm()
        {
            Text = "Mic Quality Changer v1.1.0";
            Size = new Size(460, 566);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Color.FromArgb(24, 24, 28);
            ForeColor = Color.FromArgb(240, 240, 245);
            Font = new Font("Segoe UI", 9.5f);

            BuildUI();
            RefreshHookStatus();
            EnsureIncludeLine();
            LoadSoundboard();
            SwitchTab(true);
            FormClosing += (s, e) =>
            {
                StopRecordingIfNeeded();
                StopSoundboard();
            };
        }

        private void BuildUI()
        {
            // Top Tab Bar
            Panel pnlTabs = new Panel
            {
                Location = new Point(16, 12),
                Size = new Size(412, 36),
                BackColor = Color.FromArgb(32, 32, 38)
            };

            btnTabMic = new Button
            {
                Text = "Mic Quality",
                Location = new Point(0, 0),
                Size = new Size(206, 36),
                FlatStyle = FlatStyle.Flat,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnTabMic.FlatAppearance.BorderSize = 0;
            btnTabMic.Click += (s, e) => SwitchTab(true);

            btnTabSoundboard = new Button
            {
                Text = "Soundboard (MP3)",
                Location = new Point(206, 0),
                Size = new Size(206, 36),
                FlatStyle = FlatStyle.Flat,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnTabSoundboard.FlatAppearance.BorderSize = 0;
            btnTabSoundboard.Click += (s, e) => SwitchTab(false);

            pnlTabs.Controls.Add(btnTabMic);
            pnlTabs.Controls.Add(btnTabSoundboard);
            Controls.Add(pnlTabs);

            // Tab Containers
            pnlMicTab = new Panel
            {
                Location = new Point(0, 52),
                Size = new Size(444, 475),
                BackColor = Color.FromArgb(24, 24, 28)
            };
            pnlSoundboardTab = new Panel
            {
                Location = new Point(0, 52),
                Size = new Size(444, 475),
                BackColor = Color.FromArgb(24, 24, 28)
            };

            BuildMicTab();
            BuildSoundboardTab();

            Controls.Add(pnlMicTab);
            Controls.Add(pnlSoundboardTab);
        }

        private void SwitchTab(bool showMic)
        {
            pnlMicTab.Visible = showMic;
            pnlSoundboardTab.Visible = !showMic;

            btnTabMic.BackColor = showMic ? Color.FromArgb(65, 110, 220) : Color.FromArgb(32, 32, 38);
            btnTabMic.ForeColor = showMic ? Color.White : Color.FromArgb(170, 175, 190);

            btnTabSoundboard.BackColor = !showMic ? Color.FromArgb(65, 110, 220) : Color.FromArgb(32, 32, 38);
            btnTabSoundboard.ForeColor = !showMic ? Color.White : Color.FromArgb(170, 175, 190);
        }

        private void BuildMicTab()
        {
            // Status Banner
            Panel pnlStatus = new Panel
            {
                Location = new Point(16, 4),
                Size = new Size(412, 64),
                BackColor = Color.FromArgb(36, 36, 42)
            };

            lblHookStatus = new Label
            {
                Location = new Point(12, 8),
                Size = new Size(284, 48),
                Font = new Font("Segoe UI", 8.5f),
                ForeColor = Color.FromArgb(255, 200, 90)
            };

            btnHookMic = new Button
            {
                Text = "Hook Mic",
                Location = new Point(302, 16),
                Size = new Size(96, 32),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(65, 110, 220),
                ForeColor = Color.White,
                Cursor = Cursors.Hand
            };
            btnHookMic.FlatAppearance.BorderSize = 0;
            btnHookMic.Click += (s, e) => LaunchConfigurator();

            pnlStatus.Controls.Add(lblHookStatus);
            pnlStatus.Controls.Add(btnHookMic);
            pnlMicTab.Controls.Add(pnlStatus);

            // Presets Title
            Label lblPresets = new Label
            {
                Text = "Quick Presets",
                Location = new Point(16, 80),
                Size = new Size(200, 22),
                Font = new Font("Segoe UI Semibold", 10f)
            };
            pnlMicTab.Controls.Add(lblPresets);

            // 2x2 Preset Buttons
            pnlMicTab.Controls.Add(MakePresetButton("Normal (Clean)", new Point(16, 108), Color.FromArgb(46, 130, 82), (s, e) => ApplyNormal()));
            pnlMicTab.Controls.Add(MakePresetButton("Drive-Thru / Phone", new Point(228, 108), Color.FromArgb(55, 55, 65), (s, e) => ApplyPreset("Drive-Thru / Phone", 4, 400, 2200)));
            pnlMicTab.Controls.Add(MakePresetButton("Xbox 360 / Crunch", new Point(16, 154), Color.FromArgb(180, 105, 35), (s, e) => ApplyPreset("Xbox 360 / Crunch", 22, 450, 2000)));
            pnlMicTab.Controls.Add(MakePresetButton("Deep-Fried / Blown", new Point(228, 154), Color.FromArgb(185, 50, 50), (s, e) => ApplyPreset("Deep-Fried / Blown", 38, 500, 2800)));

            // Custom Controls Title
            Label lblCustom = new Label
            {
                Text = "Custom Controls",
                Location = new Point(16, 210),
                Size = new Size(200, 22),
                Font = new Font("Segoe UI Semibold", 10f)
            };
            pnlMicTab.Controls.Add(lblCustom);

            // Sliders
            lblPreampVal = AddSliderRow(pnlMicTab, "Distortion (Preamp)", 240, 0, 45, 0, " dB", out tbPreamp);
            lblLowCutVal = AddSliderRow(pnlMicTab, "Low-Cut (Remove Bass)", 286, 20, 1000, 20, " Hz", out tbLowCut);
            lblHighCutVal = AddSliderRow(pnlMicTab, "High-Cut (Muffle Highs)", 332, 800, 12000, 12000, " Hz", out tbHighCut);

            // Apply Custom & Disable Buttons
            Button btnApply = new Button
            {
                Text = "Apply Custom",
                Location = new Point(16, 380),
                Size = new Size(132, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(65, 110, 220),
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnApply.FlatAppearance.BorderSize = 0;
            btnApply.Click += (s, e) => ApplyPreset("Custom", tbPreamp.Value, tbLowCut.Value, tbHighCut.Value);
            pnlMicTab.Controls.Add(btnApply);

            Button btnDisable = new Button
            {
                Text = "Disable FX",
                Location = new Point(156, 380),
                Size = new Size(132, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(145, 45, 45),
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnDisable.FlatAppearance.BorderSize = 0;
            btnDisable.Click += (s, e) => DisableEffects();
            pnlMicTab.Controls.Add(btnDisable);

            lblCurrentMode = new Label
            {
                Text = "Active: Ready",
                Location = new Point(296, 386),
                Size = new Size(132, 24),
                TextAlign = ContentAlignment.MiddleRight,
                ForeColor = Color.FromArgb(160, 165, 180)
            };
            pnlMicTab.Controls.Add(lblCurrentMode);

            // Mic Test Playback Row
            btnRecordTest = new Button
            {
                Text = "Record Mic Test",
                Location = new Point(16, 426),
                Size = new Size(200, 36),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(55, 55, 65),
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnRecordTest.FlatAppearance.BorderSize = 0;
            btnRecordTest.Click += (s, e) => ToggleRecordTest();
            pnlMicTab.Controls.Add(btnRecordTest);

            btnReplayTest = new Button
            {
                Text = "Replay Last Test",
                Location = new Point(228, 426),
                Size = new Size(200, 36),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(45, 45, 52),
                ForeColor = Color.FromArgb(180, 185, 195),
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand,
                Enabled = false
            };
            btnReplayTest.FlatAppearance.BorderSize = 0;
            btnReplayTest.Click += (s, e) => PlayTestWav();
            pnlMicTab.Controls.Add(btnReplayTest);
        }

        private void BuildSoundboardTab()
        {
            Button btnAddMp3 = new Button
            {
                Text = "+ Add MP3 / WAV",
                Location = new Point(16, 4),
                Size = new Size(200, 36),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(65, 110, 220),
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnAddMp3.FlatAppearance.BorderSize = 0;
            btnAddMp3.Click += (s, e) => AddSoundFiles();
            pnlSoundboardTab.Controls.Add(btnAddMp3);

            Button btnStopSb = new Button
            {
                Text = "Stop Sound",
                Location = new Point(228, 4),
                Size = new Size(200, 36),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(145, 45, 45),
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            btnStopSb.FlatAppearance.BorderSize = 0;
            btnStopSb.Click += (s, e) => StopSoundboard();
            pnlSoundboardTab.Controls.Add(btnStopSb);

            // Volume Row
            Label lblVol = new Label
            {
                Text = "Volume",
                Location = new Point(16, 52),
                Size = new Size(70, 22)
            };
            lblSbVolumeVal = new Label
            {
                Text = "80%",
                Location = new Point(374, 52),
                Size = new Size(54, 22),
                TextAlign = ContentAlignment.TopRight,
                ForeColor = Color.FromArgb(140, 190, 255)
            };
            tbSbVolume = new TrackBar
            {
                Location = new Point(88, 48),
                Size = new Size(280, 32),
                Minimum = 0,
                Maximum = 100,
                Value = 80,
                TickStyle = TickStyle.None
            };
            tbSbVolume.Scroll += (s, e) =>
            {
                lblSbVolumeVal.Text = tbSbVolume.Value + "%";
                UpdateSoundboardVolume();
            };
            pnlSoundboardTab.Controls.Add(lblVol);
            pnlSoundboardTab.Controls.Add(tbSbVolume);
            pnlSoundboardTab.Controls.Add(lblSbVolumeVal);

            // Sound Grid
            flpSounds = new FlowLayoutPanel
            {
                Location = new Point(16, 86),
                Size = new Size(412, 320),
                BackColor = Color.FromArgb(30, 30, 36),
                AutoScroll = true,
                Padding = new Padding(6)
            };
            pnlSoundboardTab.Controls.Add(flpSounds);

            lblSbStatus = new Label
            {
                Text = "Click a pad to play. Right-click a pad to rename or remove.\nTip: Route via Windows Volume Mixer + VB-Cable to send to Discord.",
                Location = new Point(16, 414),
                Size = new Size(412, 48),
                Font = new Font("Segoe UI", 8.2f),
                ForeColor = Color.FromArgb(155, 160, 175)
            };
            pnlSoundboardTab.Controls.Add(lblSbStatus);
        }

        private Button MakePresetButton(string text, Point loc, Color bg, EventHandler onClick)
        {
            Button b = new Button
            {
                Text = text,
                Location = loc,
                Size = new Size(200, 38),
                FlatStyle = FlatStyle.Flat,
                BackColor = bg,
                ForeColor = Color.White,
                Font = new Font("Segoe UI Semibold", 9.5f),
                Cursor = Cursors.Hand
            };
            b.FlatAppearance.BorderSize = 0;
            b.Click += onClick;
            return b;
        }

        private Label AddSliderRow(Control parent, string title, int y, int min, int max, int val, string unit, out TrackBar tb)
        {
            Label lblTitle = new Label
            {
                Text = title,
                Location = new Point(16, y),
                Size = new Size(165, 22)
            };
            Label lblVal = new Label
            {
                Text = val + unit,
                Location = new Point(365, y),
                Size = new Size(64, 22),
                TextAlign = ContentAlignment.TopRight,
                ForeColor = Color.FromArgb(140, 190, 255)
            };
            tb = new TrackBar
            {
                Location = new Point(180, y - 4),
                Size = new Size(182, 32),
                Minimum = min,
                Maximum = max,
                Value = val,
                TickStyle = TickStyle.None
            };
            TrackBar capturedTb = tb;
            tb.Scroll += (s, e) => { lblVal.Text = capturedTb.Value + unit; };

            parent.Controls.Add(lblTitle);
            parent.Controls.Add(tb);
            parent.Controls.Add(lblVal);
            return lblVal;
        }

        private void AddSoundFiles()
        {
            using (OpenFileDialog ofd = new OpenFileDialog())
            {
                ofd.Title = "Select MP3 or Audio Files for Soundboard";
                ofd.Filter = "Audio Files (*.mp3;*.wav;*.m4a;*.wma)|*.mp3;*.wav;*.m4a;*.wma|MP3 Files (*.mp3)|*.mp3|All Files (*.*)|*.*";
                ofd.Multiselect = true;
                if (ofd.ShowDialog() == DialogResult.OK)
                {
                    foreach (string path in ofd.FileNames)
                    {
                        soundEntries.Add(new SoundEntry
                        {
                            Name = Path.GetFileNameWithoutExtension(path),
                            FilePath = path
                        });
                    }
                    SaveSoundboard();
                    RenderSoundboardPads();
                }
            }
        }

        private void RenderSoundboardPads()
        {
            flpSounds.Controls.Clear();
            if (soundEntries.Count == 0)
            {
                Label empty = new Label
                {
                    Text = "No sounds added yet.\nClick '+ Add MP3 / WAV' above to add clips!",
                    Size = new Size(380, 60),
                    ForeColor = Color.FromArgb(140, 145, 160),
                    TextAlign = ContentAlignment.MiddleCenter,
                    Margin = new Padding(8, 110, 8, 8)
                };
                flpSounds.Controls.Add(empty);
                return;
            }

            for (int i = 0; i < soundEntries.Count; i++)
            {
                SoundEntry entry = soundEntries[i];
                Button pad = new Button
                {
                    Text = entry.Name,
                    Size = new Size(124, 58),
                    Margin = new Padding(4),
                    FlatStyle = FlatStyle.Flat,
                    BackColor = Color.FromArgb(48, 52, 64),
                    ForeColor = Color.White,
                    Font = new Font("Segoe UI Semibold", 8.8f),
                    Cursor = Cursors.Hand
                };
                pad.FlatAppearance.BorderColor = Color.FromArgb(70, 75, 92);
                pad.FlatAppearance.BorderSize = 1;
                pad.Click += (s, e) => PlaySoundboardEntry(entry);

                ContextMenuStrip menu = new ContextMenuStrip();
                menu.Items.Add("Rename", null, (s, e) => RenameSoundEntry(entry));
                menu.Items.Add("Remove", null, (s, e) =>
                {
                    soundEntries.Remove(entry);
                    SaveSoundboard();
                    RenderSoundboardPads();
                });
                pad.ContextMenuStrip = menu;
                flpSounds.Controls.Add(pad);
            }
        }

        private void RenameSoundEntry(SoundEntry entry)
        {
            using (Form dlg = new Form())
            {
                dlg.Text = "Rename Sound";
                dlg.Size = new Size(300, 130);
                dlg.FormBorderStyle = FormBorderStyle.FixedDialog;
                dlg.StartPosition = FormStartPosition.CenterParent;
                dlg.MaximizeBox = false;
                dlg.MinimizeBox = false;

                TextBox txt = new TextBox { Text = entry.Name, Location = new Point(14, 14), Width = 254 };
                Button ok = new Button { Text = "OK", DialogResult = DialogResult.OK, Location = new Point(192, 50), Width = 75 };
                dlg.Controls.Add(txt);
                dlg.Controls.Add(ok);
                dlg.AcceptButton = ok;

                if (dlg.ShowDialog(this) == DialogResult.OK && !string.IsNullOrWhiteSpace(txt.Text))
                {
                    entry.Name = txt.Text.Trim();
                    SaveSoundboard();
                    RenderSoundboardPads();
                }
            }
        }

        private void PlaySoundboardEntry(SoundEntry entry)
        {
            if (!File.Exists(entry.FilePath))
            {
                MessageBox.Show("File not found:\n" + entry.FilePath, "Missing File", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            try
            {
                StopSoundboard();
                int err = mciSendString("open \"" + entry.FilePath + "\" type mpegvideo alias sb_clip", null, 0, IntPtr.Zero);
                if (err != 0)
                {
                    MessageBox.Show("Could not open audio file (MCI error " + err + ").", "Playback Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                    return;
                }
                UpdateSoundboardVolume();
                mciSendString("play sb_clip from 0", null, 0, IntPtr.Zero);
                lblSbStatus.Text = "Playing: " + entry.Name;
                lblSbStatus.ForeColor = Color.FromArgb(110, 230, 150);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Playback failed:\n" + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void UpdateSoundboardVolume()
        {
            int vol = tbSbVolume.Value * 10;
            mciSendString("setaudio sb_clip volume to " + vol, null, 0, IntPtr.Zero);
        }

        private void StopSoundboard()
        {
            mciSendString("stop sb_clip", null, 0, IntPtr.Zero);
            mciSendString("close sb_clip", null, 0, IntPtr.Zero);
            if (lblSbStatus != null)
            {
                lblSbStatus.Text = "Click a pad to play. Right-click a pad to rename or remove.\nTip: Route via Windows Volume Mixer + VB-Cable to send to Discord.";
                lblSbStatus.ForeColor = Color.FromArgb(155, 160, 175);
            }
        }

        private void SaveSoundboard()
        {
            try
            {
                Directory.CreateDirectory(sbDataDir);
                List<string> lines = new List<string>();
                foreach (SoundEntry e in soundEntries)
                {
                    lines.Add(e.Name.Replace("|", "-") + "|" + e.FilePath);
                }
                File.WriteAllLines(SbConfigFile, lines.ToArray(), Encoding.UTF8);
            }
            catch { }
        }

        private void LoadSoundboard()
        {
            try
            {
                if (File.Exists(SbConfigFile))
                {
                    foreach (string line in File.ReadAllLines(SbConfigFile, Encoding.UTF8))
                    {
                        string[] parts = line.Split(new[] { '|' }, 2);
                        if (parts.Length == 2 && !string.IsNullOrWhiteSpace(parts[1]))
                        {
                            soundEntries.Add(new SoundEntry { Name = parts[0], FilePath = parts[1] });
                        }
                    }
                }
            }
            catch { }
            RenderSoundboardPads();
        }

        private void RefreshHookStatus()
        {
            try
            {
                using (RegistryKey key = Registry.LocalMachine.OpenSubKey(MicRegPath))
                {
                    object val = key != null ? key.GetValue("{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1") : null;
                    if (val != null)
                    {
                        lblHookStatus.Text = "Mic hooked to Equalizer APO (Microphone picun G2).\nChanges apply live!";
                        lblHookStatus.ForeColor = Color.FromArgb(110, 230, 150);
                        return;
                    }
                }
            }
            catch { }

            lblHookStatus.Text = "First-time setup: Click 'Hook Mic', go to Capture devices, check Microphone (picun G2), OK && reboot.";
            lblHookStatus.ForeColor = Color.FromArgb(255, 200, 90);
        }

        private void LaunchConfigurator()
        {
            string exePath = File.Exists(DeviceSelectorPath) ? DeviceSelectorPath : LegacyConfiguratorPath;
            if (!File.Exists(exePath))
            {
                MessageBox.Show("Equalizer APO DeviceSelector.exe was not found at:\n" + DeviceSelectorPath, "Not Found", MessageBoxButtons.OK, MessageBoxIcon.Error);
                return;
            }
            try
            {
                Process.Start(new ProcessStartInfo(exePath)
                {
                    UseShellExecute = true,
                    WorkingDirectory = Path.GetDirectoryName(exePath)
                });
            }
            catch (Exception ex)
            {
                MessageBox.Show("Could not launch DeviceSelector:\n" + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void ToggleRecordTest()
        {
            if (!isRecording)
            {
                try
                {
                    if (activePlayer != null) { activePlayer.Stop(); }
                    mciSendString("close mic_test", null, 0, IntPtr.Zero);
                    int err = mciSendString("open new Type waveaudio Alias mic_test", null, 0, IntPtr.Zero);
                    if (err != 0)
                    {
                        MessageBox.Show("Could not open microphone for recording (MCI error " + err + ").", "Mic Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                        return;
                    }
                    mciSendString("record mic_test", null, 0, IntPtr.Zero);
                    isRecording = true;
                    btnRecordTest.Text = "Stop && Play Back";
                    btnRecordTest.BackColor = Color.FromArgb(185, 50, 50);
                    lblCurrentMode.Text = "Recording... speak now!";
                    lblCurrentMode.ForeColor = Color.FromArgb(255, 120, 120);
                }
                catch (Exception ex)
                {
                    MessageBox.Show("Recording failed:\n" + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                }
            }
            else
            {
                StopRecordingIfNeeded();
                PlayTestWav();
            }
        }

        private void StopRecordingIfNeeded()
        {
            if (!isRecording) return;
            isRecording = false;
            try
            {
                mciSendString("stop mic_test", null, 0, IntPtr.Zero);
                if (File.Exists(testWavPath)) File.Delete(testWavPath);
                mciSendString("save mic_test \"" + testWavPath + "\"", null, 0, IntPtr.Zero);
                mciSendString("close mic_test", null, 0, IntPtr.Zero);
            }
            catch { }
            btnRecordTest.Text = "Record Mic Test";
            btnRecordTest.BackColor = Color.FromArgb(55, 55, 65);
        }

        private void PlayTestWav()
        {
            try
            {
                if (!File.Exists(testWavPath))
                {
                    MessageBox.Show("No test recording found yet.", "Playback", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    return;
                }
                if (activePlayer != null) activePlayer.Dispose();
                activePlayer = new SoundPlayer(testWavPath);
                activePlayer.Play();
                btnReplayTest.Enabled = true;
                btnReplayTest.ForeColor = Color.White;
                lblCurrentMode.Text = "Playing back test...";
                lblCurrentMode.ForeColor = Color.FromArgb(110, 230, 150);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Playback failed:\n" + ex.Message, "Playback Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void EnsureIncludeLine()
        {
            try
            {
                if (!Directory.Exists(EqApoConfigDir)) return;
                if (!File.Exists(MicFxPath))
                {
                    File.WriteAllText(MicFxPath, "# Mic Quality Changer\r\n");
                }
                if (File.Exists(MainConfigPath))
                {
                    string existing = File.ReadAllText(MainConfigPath);
                    if (existing.IndexOf("Include: mic_fx.txt", StringComparison.OrdinalIgnoreCase) < 0)
                    {
                        string sep = existing.EndsWith("\n") ? "" : "\r\n";
                        File.AppendAllText(MainConfigPath, sep + "Include: mic_fx.txt\r\n");
                    }
                }
                else
                {
                    File.WriteAllText(MainConfigPath, "Include: mic_fx.txt\r\n");
                }
            }
            catch (Exception ex)
            {
                MessageBox.Show("Could not update Equalizer APO config:\n" + ex.Message, "Config Error", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        private void DisableEffects()
        {
            if (activePlayer != null) { activePlayer.Stop(); }
            tbPreamp.Value = 0;
            tbLowCut.Value = 20;
            tbHighCut.Value = 12000;
            lblPreampVal.Text = "0 dB";
            lblLowCutVal.Text = "20 Hz";
            lblHighCutVal.Text = "12000 Hz";

            try
            {
                if (File.Exists(MicFxPath))
                {
                    File.WriteAllText(MicFxPath, "# Mic Quality Changer: Disabled\r\n");
                }
                lblCurrentMode.Text = "Active: Disabled";
                lblCurrentMode.ForeColor = Color.FromArgb(160, 165, 180);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Failed to disable mic FX:\n" + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void ApplyNormal()
        {
            tbPreamp.Value = 0;
            tbLowCut.Value = 20;
            tbHighCut.Value = 12000;
            lblPreampVal.Text = "0 dB";
            lblLowCutVal.Text = "20 Hz";
            lblHighCutVal.Text = "12000 Hz";

            WriteMicConfig("# Mic Quality Changer: Normal (Disabled)\r\n", "Normal (Clean)");
        }

        private void ApplyPreset(string name, int preampDb, int lowCutHz, int highCutHz)
        {
            tbPreamp.Value = Math.Max(tbPreamp.Minimum, Math.Min(tbPreamp.Maximum, preampDb));
            tbLowCut.Value = Math.Max(tbLowCut.Minimum, Math.Min(tbLowCut.Maximum, lowCutHz));
            tbHighCut.Value = Math.Max(tbHighCut.Minimum, Math.Min(tbHighCut.Maximum, highCutHz));
            lblPreampVal.Text = tbPreamp.Value + " dB";
            lblLowCutVal.Text = tbLowCut.Value + " Hz";
            lblHighCutVal.Text = tbHighCut.Value + " Hz";

            string content =
                "# Mic Quality Changer: " + name + "\r\n" +
                MicDeviceLine + "\r\n" +
                "Preamp: " + preampDb + " dB\r\n" +
                "Filter: ON HP Fc " + lowCutHz + " Hz\r\n" +
                "Filter: ON LP Fc " + highCutHz + " Hz\r\n";

            WriteMicConfig(content, name);
        }

        private void WriteMicConfig(string content, string modeLabel)
        {
            try
            {
                EnsureIncludeLine();
                File.WriteAllText(MicFxPath, content);
                lblCurrentMode.Text = "Active: " + modeLabel;
                lblCurrentMode.ForeColor = modeLabel.StartsWith("Normal")
                    ? Color.FromArgb(110, 230, 150)
                    : Color.FromArgb(255, 175, 90);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Failed to write mic_fx.txt:\n" + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        [STAThread]
        public static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new MainForm());
        }
    }
}
