using GOOT.Services;
using System;
using System.Diagnostics;
using System.Drawing;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace GOOT
{
    public partial class Form1 : Form
    {
        private static readonly string Version = Application.ProductVersion.Split('+')[0];

        private static readonly string[] ActionsEn = { "Shutdown", "Restart", "Sleep", "Hibernate", "Lock", "Log Off" };
        private static readonly string[] ActionsVn = { "Tắt máy", "Khởi động lại", "Ngủ", "Ngủ đông", "Khóa máy", "Đăng xuất" };

        // --- BIẾN GIAO DIỆN ---
        private TabControl tabControl;
        private TabPage tabCountdown, tabTime, tabProcess, tabWeekly, tabAbout;
        private Button btnLangFlag;

        // Hành động nguồn
        private Label lblAction;
        private ComboBox cboAction;

        // Phần bảo mật
        private Button btnToggleSecurity;
        private GroupBox grpSecurity;
        private TextBox txtPassword;
        private CheckBox chkPassword;
        private Button btnCancel;

        private StatusStrip statusStrip;
        private ToolStripStatusLabel lblStatusLeft;
        private ToolStripStatusLabel lblStatusRight;

        // Các biến nhập liệu thời gian
        private NumericUpDown numHoursCD, numMinutesCD, numSecondsCD;
        private NumericUpDown numHoursTime, numMinutesTime, numSecondsTime;

        // Tab Lịch biểu tuần
        private CheckedListBox chkListDays;
        private CheckBox chkSelectAllDays;
        private NumericUpDown numHoursWeekly, numMinutesWeekly;
        private Button btnStartWeekly;

        // Tab Chặn App
        private Label lblProcessHint;
        private ComboBox cboProcessName;
        private Button btnStartCountdown, btnStartTime, btnStartProcess, btnDonate, btnCheckUpdate;

        // Tab Giới thiệu
        private Label lblAppInfo;
        private LinkLabel lnkAuthor;
        private LinkLabel lnkRepo;
        private CheckBox chkStartWithWindows;

        private NotifyIcon notifyIcon;
        private ContextMenuStrip trayMenu;
        private ToolStripMenuItem mnuOpen, mnuExit;
        private System.Windows.Forms.Timer mainTimer;
        private System.Windows.Forms.Timer clockTimer;

        // --- BIẾN LOGIC ---
        private readonly AppSettings _settings;
        private DateTime _targetTime;
        private string _targetProcessName = "";
        private int _mode = 0; // 0: Idle, 1: Countdown, 2: SetTime, 3: Process, 4: Weekly
        private bool _isRunning = false;
        private bool _isEnglish = false;
        private bool _warned = false; // Đã hiện cảnh báo 30 giây chưa
        private bool _allowExit = false;
        private bool _securityExpanded = false;

        // Chiều cao (logic, 96 DPI) của phần bảo mật khi mở rộng
        private const int SecurityHeight = 150;

        public Form1()
        {
            _settings = SettingsService.Load();
            _isEnglish = _settings.IsEnglish;

            SuspendLayout();
            AutoScaleDimensions = new SizeF(96F, 96F);
            AutoScaleMode = AutoScaleMode.Dpi;
            Text = $"GOOT - Get Off On Time (v{Version})";
            Size = new Size(500, 350);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;

            try { Icon = Properties.Resources.icon; } catch { Icon = SystemIcons.Application; }

            InitializeUI();
            UpdateLanguage();
            ApplySettings(); // Gán giá trị trước khi gắn sự kiện để không kích hoạt CheckedChanged
            InitializeLogic();
            ResumeLayout(false);

            ResumeWeekly();
        }

        private void InitializeUI()
        {
            Font mainFont = new Font("Segoe UI", 9F);
            Font boldFont = new Font("Segoe UI", 9F, FontStyle.Bold);
            Font bigFont = new Font("Segoe UI", 14F, FontStyle.Bold);

            // 1. THANH TAB
            tabControl = new TabControl { Dock = DockStyle.Top, Height = 240, Font = mainFont };
            tabCountdown = new TabPage { BackColor = Color.White };
            tabTime = new TabPage { BackColor = Color.White };
            tabProcess = new TabPage { BackColor = Color.White };
            tabWeekly = new TabPage { BackColor = Color.White };
            tabAbout = new TabPage { BackColor = Color.White };

            // Khi đang chạy: chỉ cho vào Tab About và Tab của chức năng đang chạy
            tabControl.Selecting += (s, e) =>
            {
                if (!_isRunning || e.TabPage == tabAbout || e.TabPage == TabForMode(_mode)) return;
                e.Cancel = true;
                MessageBox.Show(_isEnglish ? "Task is running. Please stop it first." : "Đang chạy tác vụ. Vui lòng hủy trước khi chuyển chức năng!", "GOOT Notification");
            };

            // --- TÍNH TOÁN CĂN GIỮA ---
            int numW = 70;
            int gap = 20;
            int startX = 120;

            // --- TAB 1: ĐẾM NGƯỢC ---
            numHoursCD = new NumericUpDown { Location = new Point(startX, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center };
            numMinutesCD = new NumericUpDown { Location = new Point(startX + numW + gap, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center };
            numSecondsCD = new NumericUpDown { Location = new Point(startX + (numW + gap) * 2, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center };

            btnStartCountdown = CreateButton("START", Color.Teal, new Point(130, 110));
            tabCountdown.Controls.AddRange(new Control[] { numHoursCD, numMinutesCD, numSecondsCD, btnStartCountdown });

            // --- TAB 2: CHỌN GIỜ ---
            numHoursTime = new NumericUpDown { Location = new Point(startX, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center, Value = DateTime.Now.Hour };
            numMinutesTime = new NumericUpDown { Location = new Point(startX + numW + gap, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center, Value = DateTime.Now.Minute };
            numSecondsTime = new NumericUpDown { Location = new Point(startX + (numW + gap) * 2, 45), Width = numW, Font = bigFont, TextAlign = HorizontalAlignment.Center };

            btnStartTime = CreateButton("SET", Color.RoyalBlue, new Point(130, 110));
            tabTime.Controls.AddRange(new Control[] { numHoursTime, numMinutesTime, numSecondsTime, btnStartTime });

            // --- TAB 3: TẮT KHI MỞ APP ---
            lblProcessHint = new Label { Location = new Point(50, 25), AutoSize = true, ForeColor = Color.Gray, Font = new Font("Segoe UI", 9F, FontStyle.Italic) };
            cboProcessName = new ComboBox { Location = new Point(50, 50), Width = 380, Font = new Font("Segoe UI", 12F), DropDownStyle = ComboBoxStyle.DropDown };
            btnStartProcess = CreateButton("MONITOR", Color.DarkOrange, new Point(130, 100));
            tabProcess.Controls.AddRange(new Control[] { lblProcessHint, cboProcessName, btnStartProcess });

            // --- TAB 4: LỊCH BIỂU TUẦN ---
            chkListDays = new CheckedListBox { Location = new Point(20, 20), Width = 150, Height = 130, CheckOnClick = true, Font = new Font("Segoe UI", 9F) };
            chkSelectAllDays = new CheckBox { Text = "Select All", Location = new Point(20, 155), AutoSize = true, Font = new Font("Segoe UI", 8F) };

            numHoursWeekly = new NumericUpDown { Location = new Point(200, 50), Width = 70, Font = bigFont, TextAlign = HorizontalAlignment.Center, Value = 22 };
            numMinutesWeekly = new NumericUpDown { Location = new Point(290, 50), Width = 70, Font = bigFont, TextAlign = HorizontalAlignment.Center };
            Label lblColon = new Label { Text = ":", Location = new Point(273, 50), AutoSize = true, Font = bigFont };

            btnStartWeekly = CreateButton("SET SCHEDULE", Color.Purple, new Point(190, 110));
            btnStartWeekly.Size = new Size(240, 40);

            tabWeekly.Controls.AddRange(new Control[] { chkListDays, chkSelectAllDays, numHoursWeekly, lblColon, numMinutesWeekly, btnStartWeekly });

            // --- TAB 5: GIỚI THIỆU ---
            lblAppInfo = new Label { Text = "GOOT", Location = new Point(0, 15), Size = new Size(500, 30), TextAlign = ContentAlignment.MiddleCenter, Font = boldFont };
            lnkRepo = new LinkLabel { Location = new Point(0, 50), Size = new Size(500, 20), TextAlign = ContentAlignment.MiddleCenter, LinkBehavior = LinkBehavior.HoverUnderline };
            lnkAuthor = new LinkLabel { Text = "Author: ToanBB.Pro", Location = new Point(0, 75), Size = new Size(500, 20), TextAlign = ContentAlignment.MiddleCenter, LinkBehavior = LinkBehavior.HoverUnderline };

            // Hai nút đặt cạnh nhau, căn giữa
            btnDonate = CreateButton("☕ Buy me a coffee", Color.Gold, new Point(32, 110));
            btnDonate.Width = 200;
            btnDonate.ForeColor = Color.Black;
            btnCheckUpdate = CreateButton("Check for Updates", Color.SeaGreen, new Point(252, 110));
            btnCheckUpdate.Width = 200;

            chkStartWithWindows = new CheckBox { Text = "Start with Windows", Location = new Point(10, 185), AutoSize = true, Font = new Font("Segoe UI", 9F) };

            tabAbout.Controls.AddRange(new Control[] { lblAppInfo, lnkRepo, lnkAuthor, btnDonate, btnCheckUpdate, chkStartWithWindows });

            tabControl.TabPages.AddRange(new TabPage[] { tabCountdown, tabTime, tabWeekly, tabProcess, tabAbout });

            // CÁC NÚT KHÁC
            btnLangFlag = new Button { Size = new Size(36, 22), Location = new Point(445, 0), FlatStyle = FlatStyle.Flat, Cursor = Cursors.Hand, BackColor = Color.WhiteSmoke, BackgroundImageLayout = ImageLayout.Zoom };
            btnLangFlag.FlatAppearance.BorderSize = 0;

            btnToggleSecurity = new Button { Text = "Show Security Options", Location = new Point(10, 245), AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, BackColor = Color.WhiteSmoke, FlatStyle = FlatStyle.Flat, Font = new Font("Segoe UI", 8F), Cursor = Cursors.Hand, TextAlign = ContentAlignment.MiddleCenter };
            btnToggleSecurity.FlatAppearance.BorderColor = Color.Silver;

            lblAction = new Label { Location = new Point(240, 249), AutoSize = true, Font = mainFont };
            cboAction = new ComboBox { Location = new Point(330, 245), Width = 145, DropDownStyle = ComboBoxStyle.DropDownList, Font = mainFont };

            grpSecurity = new GroupBox { Text = "Security", Location = new Point(10, 280), Size = new Size(465, 145), Visible = false };
            chkPassword = new CheckBox { Text = "Password", Location = new Point(20, 30), AutoSize = true };
            txtPassword = new TextBox { Location = new Point(140, 28), Width = 300, PasswordChar = '•' };
            btnCancel = new Button { Text = "CANCEL", Location = new Point(130, 75), Size = new Size(200, 45), FlatStyle = FlatStyle.Flat, BackColor = Color.IndianRed, ForeColor = Color.White, Font = boldFont };
            btnCancel.FlatAppearance.BorderSize = 0;
            grpSecurity.Controls.AddRange(new Control[] { chkPassword, txtPassword, btnCancel });

            statusStrip = new StatusStrip();
            statusStrip.SizingGrip = false;
            lblStatusLeft = new ToolStripStatusLabel { Text = "Ready", Spring = true, TextAlign = ContentAlignment.MiddleLeft };
            lblStatusRight = new ToolStripStatusLabel { Text = "00:00:00", BorderSides = ToolStripStatusLabelBorderSides.Left, Padding = new Padding(10, 0, 0, 0) };
            statusStrip.Items.AddRange(new ToolStripItem[] { lblStatusLeft, lblStatusRight });

            mnuOpen = new ToolStripMenuItem();
            mnuExit = new ToolStripMenuItem();
            trayMenu = new ContextMenuStrip();
            trayMenu.Items.AddRange(new ToolStripItem[] { mnuOpen, mnuExit });
            notifyIcon = new NotifyIcon { Icon = Icon, Text = "GOOT", Visible = false, ContextMenuStrip = trayMenu };

            Controls.Add(btnLangFlag);
            Controls.Add(btnToggleSecurity);
            Controls.Add(lblAction);
            Controls.Add(cboAction);
            Controls.Add(grpSecurity);
            Controls.Add(tabControl);
            Controls.Add(statusStrip);
            btnLangFlag.BringToFront();
        }

        private Button CreateButton(string text, Color color, Point loc) =>
            new Button { Text = text, Location = loc, Size = new Size(220, 40), FlatStyle = FlatStyle.Flat, BackColor = color, ForeColor = Color.White, Font = new Font("Segoe UI", 9F, FontStyle.Bold), Cursor = Cursors.Hand, FlatAppearance = { BorderSize = 0 } };

        private void InitializeLogic()
        {
            mainTimer = new System.Windows.Forms.Timer { Interval = 1000 };
            mainTimer.Tick += MainTimer_Tick;

            clockTimer = new System.Windows.Forms.Timer { Interval = 1000 };
            clockTimer.Tick += (s, e) => { lblStatusRight.Text = DateTime.Now.ToString("HH:mm:ss"); };
            clockTimer.Start();

            // Cấu hình tuần hoàn
            MakeCyclic(numHoursCD, 99); MakeCyclic(numMinutesCD, 59); MakeCyclic(numSecondsCD, 59);
            MakeCyclic(numHoursTime, 23); MakeCyclic(numMinutesTime, 59); MakeCyclic(numSecondsTime, 59);
            MakeCyclic(numHoursWeekly, 23); MakeCyclic(numMinutesWeekly, 59);

            chkSelectAllDays.CheckedChanged += (s, e) =>
            {
                for (int i = 0; i < chkListDays.Items.Count; i++)
                    chkListDays.SetItemChecked(i, chkSelectAllDays.Checked);
            };

            btnLangFlag.Click += (s, e) =>
            {
                _isEnglish = !_isEnglish;
                UpdateLanguage();
                SaveSettings();
            };
            chkStartWithWindows.CheckedChanged += (s, e) => SetStartup(chkStartWithWindows.Checked);
            chkPassword.CheckedChanged += (s, e) => SaveSettings();
            cboAction.SelectedIndexChanged += (s, e) =>
            {
                if (cboAction.SelectedIndex >= 0) _settings.Action = (PowerAction)cboAction.SelectedIndex;
            };

            // Liệt kê các tiến trình đang chạy khi mở danh sách (vẫn cho phép gõ tay)
            cboProcessName.DropDown += (s, e) =>
            {
                string text = cboProcessName.Text;
                string[] names = Process.GetProcesses()
                    .Select(p => { using (p) return p.ProcessName; })
                    .Distinct(StringComparer.OrdinalIgnoreCase)
                    .OrderBy(n => n, StringComparer.OrdinalIgnoreCase)
                    .ToArray();
                cboProcessName.Items.Clear();
                cboProcessName.Items.AddRange(names);
                cboProcessName.Text = text;
            };

            tabControl.SelectedIndexChanged += (s, e) => SyncLayout();
            btnToggleSecurity.Click += (s, e) => { _securityExpanded = !_securityExpanded; SyncLayout(); };

            btnStartCountdown.Click += (s, e) => StartCountdown();
            btnStartTime.Click += (s, e) => StartScheduledTime();
            btnStartProcess.Click += (s, e) => StartProcessWatch();
            btnStartWeekly.Click += (s, e) => StartWeeklyClick();

            btnCancel.Click += (s, e) =>
            {
                if (_isRunning) BtnCancel_Click(s, e);
                else TriggerActiveStart();
            };
            btnDonate.Click += (s, e) => ShowDonationDialog();
            btnCheckUpdate.Click += async (s, e) => await CheckForUpdateAsync(silent: false);
            Shown += async (s, e) => { if (!_isRunning) await CheckForUpdateAsync(silent: true); };
            lnkAuthor.Click += (s, e) => OpenUrl("https://www.facebook.com/toanbb.pro/");
            lnkRepo.Click += (s, e) => OpenUrl("https://github.com/toanbbpro/GOOT");

            mnuOpen.Click += (s, e) => RestoreFromTray();
            mnuExit.Click += (s, e) =>
            {
                if (_isRunning && _settings.UsePassword && !ConfirmPassword()) return;
                _allowExit = true;
                Application.Exit();
            };
            notifyIcon.MouseDoubleClick += (s, e) => RestoreFromTray();
        }

        // --- CẬP NHẬT ---
        private async Task CheckForUpdateAsync(bool silent)
        {
            btnCheckUpdate.Enabled = false;
            try
            {
                UpdateInfo? info = await UpdateService.CheckForUpdateAsync(Version);
                if (info == null)
                {
                    if (!silent) MessageBox.Show(_isEnglish ? "You are on the latest version." : "Bạn đang dùng phiên bản mới nhất.", "GOOT");
                    return;
                }

                string question = _isEnglish
                    ? $"New version v{info.Version} is available. Update now?"
                    : $"Đã có phiên bản mới v{info.Version}. Cập nhật ngay?";
                if (MessageBox.Show(question, "GOOT", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;

                if (_isRunning)
                {
                    MessageBox.Show(_isEnglish ? "Please stop the active task before updating." : "Vui lòng hủy tác vụ đang chạy trước khi cập nhật.", "GOOT");
                    return;
                }

                if (await UpdateService.DownloadAndApplyAsync(info.DownloadUrl)) Application.Exit();
                else MessageBox.Show(_isEnglish ? "Update failed. Please try again later." : "Cập nhật thất bại. Vui lòng thử lại sau.", "GOOT");
            }
            finally
            {
                if (!IsDisposed) btnCheckUpdate.Enabled = true; // Form có thể đã đóng sau Application.Exit()
            }
        }

        private static void OpenUrl(string url)
        {
            try { Process.Start(new ProcessStartInfo { FileName = url, UseShellExecute = true }); } catch { }
        }

        // --- HÀM LƯU / TẢI SETTINGS ---
        private void ApplySettings()
        {
            numHoursWeekly.Value = Math.Clamp(_settings.WeeklyHour, 0, 23);
            numMinutesWeekly.Value = Math.Clamp(_settings.WeeklyMinute, 0, 59);
            foreach (int i in _settings.WeeklyDays ?? Array.Empty<int>())
                if (i >= 0 && i < chkListDays.Items.Count) chkListDays.SetItemChecked(i, true);

            // Bản cũ (v1.3.x) chỉ có mật khẩu dạng rõ -> coi như chưa đặt mật khẩu
            _settings.UsePassword = _settings.UsePassword && !string.IsNullOrEmpty(_settings.PasswordHash);
            chkPassword.Checked = _settings.UsePassword;
            txtPassword.PlaceholderText = _settings.UsePassword ? "••••••" : "";
            chkStartWithWindows.Checked = SettingsService.IsStartupEnabled();
        }

        private void SaveSettings()
        {
            _settings.WeeklyHour = (int)numHoursWeekly.Value;
            _settings.WeeklyMinute = (int)numMinutesWeekly.Value;
            _settings.WeeklyDays = chkListDays.CheckedIndices.Cast<int>().ToArray();
            _settings.IsEnglish = _isEnglish;

            // Chỉ lưu hash, không bao giờ giữ mật khẩu dạng rõ
            if (!chkPassword.Checked) _settings.PasswordHash = "";
            else if (txtPassword.Text.Length > 0)
            {
                _settings.PasswordHash = SettingsService.HashPassword(txtPassword.Text);
                txtPassword.Clear();
            }
            _settings.UsePassword = !string.IsNullOrEmpty(_settings.PasswordHash);
            txtPassword.PlaceholderText = _settings.UsePassword ? "••••••" : "";

            try { SettingsService.Save(_settings); } catch { }
        }

        // AUTO RESUME lịch tuần sau khi khởi động
        private void ResumeWeekly()
        {
            if (!_settings.IsWeeklyActive) return;
            tabControl.SelectedTab = tabWeekly;
            StartWeekly();
        }

        private void StartWeekly()
        {
            DateTime? nextRun = GetNextWeeklyTime((int)numHoursWeekly.Value, (int)numMinutesWeekly.Value);
            if (!nextRun.HasValue) return;
            _targetTime = nextRun.Value;
            StartSystem(4, (_isEnglish ? "Next run: " : "Lần chạy tới: ") + _targetTime.ToString("dd/MM HH:mm"));
        }

        private void MakeCyclic(NumericUpDown nud, int max)
        {
            nud.Minimum = -1;
            nud.Maximum = max + 1;
            nud.ValueChanged += (s, e) =>
            {
                if (nud.Value >= max + 1) nud.Value = 0;
                if (nud.Value <= -1) nud.Value = max;
            };
        }

        private void SetStartup(bool enable)
        {
            try { SettingsService.SetStartup(enable); }
            catch (Exception ex) { MessageBox.Show("Error: " + ex.Message); }
        }

        private DateTime? GetNextWeeklyTime(int hour, int minute)
        {
            DateTime now = DateTime.Now;
            DateTime checkDate = new DateTime(now.Year, now.Month, now.Day, hour, minute, 0);

            for (int i = 0; i < 8; i++)
            {
                if (i == 0 && checkDate < now)
                {
                    checkDate = checkDate.AddDays(1);
                    continue;
                }

                int dayIndex = (int)checkDate.DayOfWeek;
                if (chkListDays.GetItemChecked(dayIndex))
                    return checkDate;

                checkDate = checkDate.AddDays(1);
            }
            return null;
        }

        private string ActionName() => (_isEnglish ? ActionsEn : ActionsVn)[(int)_settings.Action];

        private string AtText(DateTime t) => $"{ActionName()} {(_isEnglish ? "at" : "lúc")}: {t:HH:mm:ss}";

        private TabPage? TabForMode(int mode) => mode switch
        {
            1 => tabCountdown,
            2 => tabTime,
            3 => tabProcess,
            4 => tabWeekly,
            _ => null
        };

        private void StartCountdown()
        {
            TimeSpan span = new TimeSpan((int)numHoursCD.Value, (int)numMinutesCD.Value, (int)numSecondsCD.Value);
            if (span <= TimeSpan.Zero)
            {
                MessageBox.Show(_isEnglish ? "Please set a countdown greater than 00:00:00." : "Vui lòng đặt thời gian đếm ngược lớn hơn 00:00:00.", "GOOT");
                return;
            }
            _targetTime = DateTime.Now + span;
            StartSystem(1, AtText(_targetTime));
        }

        private void StartScheduledTime()
        {
            DateTime now = DateTime.Now;
            DateTime selected = new DateTime(now.Year, now.Month, now.Day, (int)numHoursTime.Value, (int)numMinutesTime.Value, (int)numSecondsTime.Value);
            if (selected < now) selected = selected.AddDays(1);
            _targetTime = selected;
            StartSystem(2, AtText(_targetTime));
        }

        private void StartProcessWatch()
        {
            string name = cboProcessName.Text.Trim().ToLower();
            if (name.EndsWith(".exe")) name = name[..^4];
            if (name.Length == 0) return;
            _targetProcessName = name;
            StartSystem(3, (_isEnglish ? "Watching: " : "Đang canh: ") + _targetProcessName);
        }

        private void StartWeeklyClick()
        {
            if (chkListDays.CheckedItems.Count == 0)
            {
                MessageBox.Show(_isEnglish ? "Please select at least one day." : "Vui lòng chọn ít nhất một ngày.");
                return;
            }
            StartWeekly();
        }

        private Button? ActiveStartButton()
        {
            if (tabControl.SelectedTab == tabCountdown) return btnStartCountdown;
            if (tabControl.SelectedTab == tabTime) return btnStartTime;
            if (tabControl.SelectedTab == tabProcess) return btnStartProcess;
            if (tabControl.SelectedTab == tabWeekly) return btnStartWeekly;
            return null;
        }

        private void TriggerActiveStart()
        {
            if (tabControl.SelectedTab == tabCountdown) StartCountdown();
            else if (tabControl.SelectedTab == tabTime) StartScheduledTime();
            else if (tabControl.SelectedTab == tabProcess) StartProcessWatch();
            else if (tabControl.SelectedTab == tabWeekly) StartWeeklyClick();
        }

        private void SyncLayout()
        {
            bool onAbout = tabControl.SelectedTab == tabAbout;
            bool showSecurity = !onAbout && (_isRunning || _securityExpanded);

            btnToggleSecurity.Visible = !onAbout;
            lblAction.Visible = !onAbout;
            cboAction.Visible = !onAbout;

            if (grpSecurity.Visible != showSecurity)
            {
                grpSecurity.Visible = showSecurity;
                Height += (showSecurity ? 1 : -1) * LogicalToDeviceUnits(SecurityHeight);
            }

            // Chỉ hiện nút Đặt lịch ở tab khi chưa chạy và không mở phần bảo mật
            bool showTabStart = !_isRunning && !showSecurity;
            btnStartCountdown.Visible = showTabStart;
            btnStartTime.Visible = showTabStart;
            btnStartProcess.Visible = showTabStart;
            btnStartWeekly.Visible = showTabStart;

            if (_isRunning)
            {
                btnCancel.Visible = true;
                btnCancel.BackColor = Color.IndianRed;
                btnCancel.Text = _isEnglish ? "STOP NOW" : "DỪNG NGAY";
            }
            else if (showSecurity && ActiveStartButton() is Button active)
            {
                btnCancel.Visible = true;
                btnCancel.BackColor = active.BackColor;
                btnCancel.Text = active.Text;
            }
            else
            {
                btnCancel.Visible = false;
            }

            UpdateSecurityButtonText();
        }

        private void UpdateSecurityButtonText()
        {
            if (_isEnglish) btnToggleSecurity.Text = grpSecurity.Visible ? "Hide Security Options" : "Show Security Options";
            else btnToggleSecurity.Text = grpSecurity.Visible ? "Ẩn tùy chọn bảo mật" : "Hiện tùy chọn bảo mật";
        }

        private void UpdateLanguage()
        {
            bool[] checkedDays = new bool[7];
            if (chkListDays.Items.Count > 0)
                for (int i = 0; i < 7; i++) checkedDays[i] = chkListDays.GetItemChecked(i);

            chkListDays.Items.Clear();

            if (_isEnglish)
            {
                try { btnLangFlag.BackgroundImage = Properties.Resources.flag_us; } catch { btnLangFlag.Text = "US"; }

                tabCountdown.Text = "Countdown"; tabTime.Text = "Schedule"; tabProcess.Text = "Auto Close";
                tabWeekly.Text = "Weekly"; tabAbout.Text = "About";

                btnStartCountdown.Text = "START"; btnStartTime.Text = "SET"; btnStartProcess.Text = "MONITOR";
                btnStartWeekly.Text = "SET SCHEDULE";

                lblProcessHint.Text = "Type or pick a process name (e.g., chrome, notepad)";
                lblAppInfo.Text = $"GOOT - Get Off On Time\nVersion {Version}";
                lnkRepo.Text = "Homepage: GitHub Repo";
                lnkAuthor.Text = "Author: ToanBB.Pro";
                btnCheckUpdate.Text = "Check for Updates";
                lblAction.Text = "Action:";
                grpSecurity.Text = "Security Control"; chkPassword.Text = "Require Password";
                btnCancel.Text = _isRunning ? "STOP NOW" : "CANCEL";
                chkStartWithWindows.Text = "Start with Windows";
                chkSelectAllDays.Text = "Select All";

                chkListDays.Items.AddRange(new object[] { "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday" });
                mnuOpen.Text = "Open GOOT"; mnuExit.Text = "Exit";
                if (!_isRunning) lblStatusLeft.Text = "Ready";
            }
            else
            {
                try { btnLangFlag.BackgroundImage = Properties.Resources.flag_vn; } catch { btnLangFlag.Text = "VN"; }

                tabCountdown.Text = "Đếm ngược"; tabTime.Text = "Chọn giờ"; tabProcess.Text = "Tắt khi mở app";
                tabWeekly.Text = "Lịch tuần"; tabAbout.Text = "Giới thiệu";

                btnStartCountdown.Text = "BẮT ĐẦU"; btnStartTime.Text = "HẸN GIỜ"; btnStartProcess.Text = "THEO DÕI";
                btnStartWeekly.Text = "ĐẶT LỊCH TẮT";

                lblProcessHint.Text = "Gõ hoặc chọn tên app cần theo dõi (ví dụ: chrome, notepad)";
                lblAppInfo.Text = $"GOOT - Get Off On Time\nPhiên bản {Version}";
                lnkRepo.Text = "Trang chủ: GitHub Repo";
                lnkAuthor.Text = "Tác giả: ToanBB.Pro";
                btnCheckUpdate.Text = "Kiểm tra cập nhật";
                lblAction.Text = "Hành động:";
                grpSecurity.Text = "Bảo mật"; chkPassword.Text = "Dùng mật khẩu";
                btnCancel.Text = _isRunning ? "DỪNG NGAY" : "HỦY HẸN GIỜ";
                chkStartWithWindows.Text = "Chạy cùng Windows";
                chkSelectAllDays.Text = "Chọn tất cả";

                chkListDays.Items.AddRange(new object[] { "Chủ Nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy" });
                mnuOpen.Text = "Mở GOOT"; mnuExit.Text = "Thoát";
                if (!_isRunning) lblStatusLeft.Text = "Sẵn sàng";
            }

            UpdateSecurityButtonText();
            for (int i = 0; i < 7; i++) chkListDays.SetItemChecked(i, checkedDays[i]);

            cboAction.Items.Clear();
            cboAction.Items.AddRange(_isEnglish ? ActionsEn : ActionsVn);
            cboAction.SelectedIndex = (int)_settings.Action;
            SyncLayout();
        }

        private void RestoreFromTray()
        {
            Show();
            WindowState = FormWindowState.Normal;
            Activate();
            notifyIcon.Visible = false;
        }

        protected override void OnResize(EventArgs e)
        {
            base.OnResize(e);
            if (WindowState == FormWindowState.Minimized) { Hide(); notifyIcon.Visible = true; }
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            // Ấn X chỉ ẩn xuống tray; muốn thoát phải chọn Thoát ở menu tray
            if (!_allowExit && e.CloseReason == CloseReason.UserClosing)
            {
                e.Cancel = true;
                Hide();
                notifyIcon.Visible = true;
                return;
            }
            base.OnFormClosing(e);
        }

        protected override void OnFormClosed(FormClosedEventArgs e)
        {
            SaveSettings();
            notifyIcon.Dispose();
            trayMenu.Dispose();
            base.OnFormClosed(e);
        }

        private bool ConfirmPassword()
        {
            if (!_settings.UsePassword) return true;
            string? input = Prompt.ShowDialog(_isEnglish ? "Enter password:" : "Nhập mật khẩu:", _isEnglish ? "Verify" : "Xác thực");
            if (input == null) return false;
            if (SettingsService.VerifyPassword(input, _settings.PasswordHash)) return true;
            MessageBox.Show(_isEnglish ? "Wrong password." : "Sai mật khẩu.", "GOOT");
            return false;
        }

        // --- HÀM KHÓA/MỞ CONTROL TRONG TAB ---
        private void ToggleCurrentTabControls(TabPage? page, bool enable)
        {
            if (page == null) return;
            foreach (Control c in page.Controls) c.Enabled = enable;
        }

        private void StartSystem(int mode, string msg)
        {
            if (chkPassword.Checked && txtPassword.Text.Length == 0 && string.IsNullOrEmpty(_settings.PasswordHash))
            {
                MessageBox.Show(_isEnglish ? "Please enter a password." : "Vui lòng nhập mật khẩu.", "GOOT");
                return;
            }

            _mode = mode; _isRunning = true; _warned = false;
            _settings.IsWeeklyActive = mode == 4;
            SaveSettings();

            lblStatusLeft.Text = msg; lblStatusLeft.ForeColor = Color.Red;

            // Khóa Input bảo mật, hành động và Tab đang chạy
            chkPassword.Enabled = txtPassword.Enabled = cboAction.Enabled = btnToggleSecurity.Enabled = false;
            ToggleCurrentTabControls(TabForMode(mode), false);

            if (mode == 4)
            {
                // ĐỒNG BỘ STARTUP: Nếu chạy Weekly -> Bắt buộc bật Startup và khóa lại
                if (chkStartWithWindows.Checked) SetStartup(true);
                else chkStartWithWindows.Checked = true; // CheckedChanged sẽ gọi SetStartup
                chkStartWithWindows.Enabled = false;
            }

            mainTimer.Start();
            UpdateLanguage();
        }

        private void StopSystem()
        {
            mainTimer.Stop(); _isRunning = false;

            // Mở lại Input bảo mật, hành động và Tab
            chkPassword.Enabled = txtPassword.Enabled = cboAction.Enabled = btnToggleSecurity.Enabled = true;
            ToggleCurrentTabControls(TabForMode(_mode), true);
            chkStartWithWindows.Enabled = true;

            _settings.IsWeeklyActive = false;
            SaveSettings();

            lblStatusLeft.ForeColor = Color.Black;
            UpdateLanguage();
        }

        private void BtnCancel_Click(object? sender, EventArgs e)
        {
            if (_isRunning && ConfirmPassword()) StopSystem();
        }

        private void MainTimer_Tick(object? sender, EventArgs e)
        {
            if (_mode == 3)
            {
                Process[] procs = Process.GetProcessesByName(_targetProcessName);
                bool found = procs.Length > 0;
                foreach (Process p in procs) p.Dispose();
                if (found) ExecuteAction();
                return;
            }

            TimeSpan remain = _targetTime - DateTime.Now;
            if (remain.TotalSeconds <= 0)
            {
                ExecuteAction();
                return;
            }

            if (!_warned && remain.TotalSeconds <= 30)
            {
                _warned = true;
                notifyIcon.Visible = true;
                notifyIcon.ShowBalloonTip(5000, "GOOT", _isEnglish ? $"{ActionName()} in 30 seconds!" : $"{ActionName()} sau 30 giây!", ToolTipIcon.Warning);
            }

            string prefix = _isEnglish ? "Remaining: " : "Còn lại: ";
            lblStatusLeft.Text = prefix + remain.ToString(_mode == 4 && remain.TotalHours > 24 ? @"dd\.hh\:mm\:ss" : @"hh\:mm\:ss");
        }

        private void ExecuteAction()
        {
            mainTimer.Stop(); // Dừng trước để không bao giờ lặp lại
            try { PowerService.Execute(_settings.Action); }
            catch (Exception ex) { MessageBox.Show("Error: " + ex.Message); }

            // Lịch tuần: lên lịch lần tiếp theo (cho Sleep/Lock...), các chế độ khác thì dừng
            DateTime? next = _mode == 4 ? GetNextWeeklyTime((int)numHoursWeekly.Value, (int)numMinutesWeekly.Value) : null;
            if (next.HasValue)
            {
                _targetTime = next.Value;
                _warned = false;
                mainTimer.Start();
            }
            else StopSystem();
        }

        private void ShowDonationDialog()
        {
            using Form f = new Form { Text = "Donate", Size = new Size(320, 440), StartPosition = FormStartPosition.CenterParent, FormBorderStyle = FormBorderStyle.FixedToolWindow, BackColor = Color.White };
            PictureBox pb = new PictureBox { Size = new Size(240, 240), Location = new Point(35, 15), SizeMode = PictureBoxSizeMode.Zoom, BorderStyle = BorderStyle.FixedSingle };
            try { pb.Image = Properties.Resources.qr; } catch { }

            Label lb = new Label
            {
                Text = "TP BANK: 03024836402\nContent: Buy coffee",
                Location = new Point(10, 270),
                Size = new Size(300, 60),
                TextAlign = ContentAlignment.MiddleCenter,
                Font = new Font("Segoe UI", 10F, FontStyle.Bold)
            };

            Button btn = new Button { Text = "Close", Location = new Point(110, 345), Size = new Size(100, 35) };
            btn.Click += (s, e) => f.Close();

            f.Controls.AddRange(new Control[] { pb, lb, btn });
            f.ShowDialog();
        }
    }

    public static class Prompt
    {
        // Trả về null nếu người dùng hủy
        public static string? ShowDialog(string text, string caption)
        {
            using Form prompt = new Form { Width = 300, Height = 160, Text = caption, StartPosition = FormStartPosition.CenterScreen, FormBorderStyle = FormBorderStyle.FixedDialog, MaximizeBox = false, MinimizeBox = false, TopMost = true };
            Label l = new Label { Text = text, Left = 20, Top = 15, Width = 240 };
            TextBox t = new TextBox { Left = 20, Top = 40, Width = 240, PasswordChar = '•' };
            Button b = new Button { Text = "OK", Left = 180, Width = 80, Top = 75, DialogResult = DialogResult.OK };
            prompt.Controls.AddRange(new Control[] { l, t, b });
            prompt.AcceptButton = b;
            return prompt.ShowDialog() == DialogResult.OK ? t.Text : null;
        }
    }
}
