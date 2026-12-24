import 'dart:async';
import 'dart:math' as math;

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoAlertDialog, CupertinoDialogAction;
import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'appearance_colors.dart';
import 'appearance_controls.dart';
import 'appearance_editor.dart';
import 'appearance_layout.dart';
import 'appearance_themes.dart';
import 'mobile_word.dart';
import 'palette.dart';
import 'profile.dart';

Future<void> showFocusAppearance(
  BuildContext context,
  FocusProfile profile,
  ReadingSettings settings, {
  ReadingSession? reader,
}) async {
  if (!profile.loaded) await profile.ready;
  if (!context.mounted) return;
  await showReaderSheet<void>(
    context: context,
    timing: SheetMotion.preview,
    edgeToEdge: true,
    backgroundColor: Colors.transparent,
    constraints: BoxConstraints(
      maxWidth: MediaQuery.sizeOf(context).longestSide,
    ),
    builder: (_) => FocusAppearance(profile, settings, reader: reader),
  );
  await profile.flush();
}

class FocusAppearance extends StatefulWidget {
  const FocusAppearance(this.profile, this.settings, {this.reader, super.key});
  final FocusProfile profile;
  final ReadingSettings settings;
  final ReadingSession? reader;
  @override
  State<FocusAppearance> createState() => _FocusAppearanceState();
}

class _FocusAppearanceState extends State<FocusAppearance> {
  FocusPanel panel = FocusPanel.themes;
  FocusInk slot = FocusInk.text;
  FocusProfile get profile => widget.profile;
  PageStorageBucket scroll = PageStorageBucket();
  bool get root => panel == FocusPanel.themes;
  void open(FocusPanel p) => setState(() => panel = p);
  void back() => open(
    panel == FocusPanel.edit || panel == FocusPanel.words
        ? FocusPanel.themes
        : FocusPanel.edit,
  );

  Future<void> duplicate() async {
    final name = await showDialog<String>(
      context: context,
      builder: (_) => FocusNameDialog(profile),
    );
    if (name == null || !mounted) return;
    profile.change((c) => c.duplicate(name));
    scroll = PageStorageBucket();
    open(FocusPanel.themes);
  }

  Future<void> confirm(bool delete) async {
    final w = context.words;
    final name = presetLabel(w, profile.design);
    final yes = await showDialog<bool>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: Text(
          delete ? w.rsvpConfirmDelete(name) : w.rsvpResetQuestion(name),
        ),
        actions: [
          CupertinoDialogAction(
            onPressed: () => Navigator.pop(c),
            child: Text(w.commonCancel),
          ),
          CupertinoDialogAction(
            isDestructiveAction: true,
            onPressed: () => Navigator.pop(c, true),
            child: Text(delete ? w.rsvpDelete : w.rsvpReset),
          ),
        ],
      ),
    );
    if (yes != true || !mounted) return;
    if (delete) {
      profile.change((c) => c.removeCopy());
      open(FocusPanel.themes);
    } else {
      profile.update(profile.design.reset());
    }
  }

  @override
  void initState() {
    super.initState();
    unawaited(loadFonts());
  }

  Future<void> loadFonts() async {
    try {
      await profile.fonts.ensure();
      if (mounted) setState(() {});
    } on Object {
      return;
    }
  }

  String title(ReaderStrings w) => switch (panel) {
    FocusPanel.themes => w.rsvpThemes,
    FocusPanel.words => w.readerWordsAtOnce,
    FocusPanel.edit => w.rsvpEdit,
    FocusPanel.font => w.readerTypeface,
    FocusPanel.weight => w.rsvpWeight,
    FocusPanel.accentWeight => w.rsvpHighlightWeight,
    FocusPanel.color => slotLabel(w, slot),
  };

  Widget body(BuildContext context, int words, bool serif) {
    final w = context.words;
    final look = widget.settings;
    final design = profile.design;
    final catalog = profile.fonts.catalog;
    final family = design.family ?? (serif ? 'serif' : 'inter');
    final current = catalog?.current(family) ?? family;
    final fonts = {
      'serif': 'Newsreader',
      'inter': 'Inter',
      if (catalog != null)
        for (final name in catalog.families.keys) 'font:$name': name,
    };
    final dial = panel == FocusPanel.weight
        ? FocusDial.weight
        : FocusDial.accentWeight;
    return switch (panel) {
      FocusPanel.themes => FocusThemes(
        profile,
        words: words,
        defaultSerif: serif,
        chooseWords: () => open(FocusPanel.words),
        customize: displayOf(context).short
            ? null
            : () => open(FocusPanel.edit),
      ),
      FocusPanel.words => Column(
        children: [
          if (look.focusVoice)
            Padding(
              padding: const EdgeInsets.all(12),
              child: text(w.rsvpSpeech, 16, phone: PhoneText.body),
            ),
          FocusGroup([
            for (final (index, label) in [
              w.readerOne,
              w.readerTwo,
              w.readerThree,
            ].indexed)
              FocusRow(label, () {
                final r = widget.reader;
                if (r != null) {
                  r.adjust('focusWords', '${index + 1}');
                } else {
                  StyleScope.of(
                    context,
                  )?.change((s) => s.set('focusWords', '${index + 1}'));
                }
                setState(() {});
              }, checked: look.words == index + 1),
          ]),
        ],
      ),
      FocusPanel.edit => FocusEditor(
        profile,
        words,
        fonts[current] ?? 'Newsreader',
        open: open,
        pick: (key) {
          slot = key;
          open(FocusPanel.color);
        },
        duplicate: duplicate,
        reset: () => confirm(false),
        remove: () => confirm(true),
      ),
      FocusPanel.color => FocusColorPicker(profile, slot),
      FocusPanel.font => FocusGroup([
        for (final entry in fonts.entries)
          FocusRow(
            entry.value,
            () => profile.update(
              design.withFont(catalog?.stamp(entry.key) ?? entry.key),
            ),
            checked: entry.key == current,
            typeface: entry.key.startsWith('font:')
                ? entry.key == current
                      ? profile.family
                      : null
                : entry.value,
          ),
      ]),
      FocusPanel.weight || FocusPanel.accentWeight => FocusGroup([
        for (int n = dial.min; n <= dial.max; n++)
          FocusRow(
            weightLabel(w, n),
            () => profile.update(design.set(dial, n)),
            checked: design.value(dial) == n,
          ),
      ]),
    };
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, look = widget.settings;
    final landscape = displayOf(context).short;
    final serif = focusTypeface(context, look) == 'serif';
    final contrast =
        MediaQuery.highContrastOf(context) ||
        Tones.of(context) == Tones.contrast;
    final words = look.focusVoice ? 1 : look.words;
    final sample = w.rsvpSample.split(' ');
    final value =
        widget.reader?.word ??
        (words == 1 ? w.rsvpPreview : sample.take(words).join(' '));
    void close() => Navigator.pop(context);
    return PopScope<void>(
      canPop: root,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) back();
      },
      child: ToneScope(
        contrast ? Tones.contrast : Tones.phoneDark,
        child: ListenableBuilder(
          listenable: profile,
          builder: (context, _) {
            final paint = FocusPaint(
              profile.design,
              font: profile.family,
              contrast: contrast,
            );
            final b = profile.collection.brightness;
            final trailing = root && displayOf(context).mobile;
            final leave = circle(
              root ? w.commonClose : w.commonBack,
              root ? Icons.close_rounded : Icons.chevron_left_rounded,
              root ? close : back,
            );
            final header = Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
              child: Row(
                children: [
                  if (!trailing) leave,
                  gap(9),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: text(
                        title(w),
                        19,
                        bold: true,
                        tracking: -.45,
                        align: root ? TextAlign.start : TextAlign.center,
                        lines: 2,
                        phone: PhoneText.body,
                      ),
                    ),
                  ),
                  if (landscape && root)
                    circle(
                      w.rsvpCustomize,
                      Icons.tune_rounded,
                      () => open(FocusPanel.edit),
                    ),
                  if (trailing) ...[gap(9), leave],
                  if (!root) ...[
                    gap(9),
                    circle(
                      w.commonDone,
                      Icons.check_rounded,
                      close,
                      primary: true,
                    ),
                  ],
                ],
              ),
            );
            final menu = GlassSurface(
              radius: landscape ? 30 : 40,
              child: Material(
                color: const Color(0x44111114),
                child: Column(
                  children: [
                    const SheetGrip(),
                    header,
                    Expanded(
                      child: PageStorage(
                        bucket: scroll,
                        child: SingleChildScrollView(
                          key: PageStorageKey(panel),
                          padding: EdgeInsets.fromLTRB(
                            18,
                            4,
                            18,
                            math.max(20, MediaQuery.paddingOf(context).bottom),
                          ),
                          child: TweenAnimationBuilder<double>(
                            duration: motion(context, 170),
                            tween: Tween(begin: .65, end: 1),
                            curve: curve,
                            builder: (_, a, child) =>
                                Opacity(opacity: a, child: child),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                if (!profile.store.available)
                                  Padding(
                                    padding: const EdgeInsets.only(bottom: 8),
                                    child: text(
                                      w.clientDisplaySettingsWillLastUntilYouClose,
                                      14,
                                      color: muted,
                                      phone: PhoneText.second,
                                    ),
                                  ),
                                body(context, words, serif),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            );
            final preview = GestureDetector(
              behavior: HitTestBehavior.opaque,
              excludeFromSemantics: true,
              onTap: root ? close : back,
              child: MobileWord(
                value,
                paint,
                defaultSerif: serif,
                phrase: words > 1,
                landscape: landscape,
                preview: true,
              ),
            );
            return FocusSheetLayout(
              panel: panel,
              brightness: b,
              paint: paint,
              fonts: (profile.fonts.catalog?.families.length ?? 0) + 2,
              hasCopies:
                  profile.collection.items.length > FocusPreset.values.length,
              progress: panel == FocusPanel.color && slot == FocusInk.progress,
              preview: preview,
              menu: menu,
            );
          },
        ),
      ),
    );
  }
}
