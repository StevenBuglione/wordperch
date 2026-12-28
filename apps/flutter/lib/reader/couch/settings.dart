import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../data/reading_settings.dart';
import '../../data/release.dart' show appLabel;
import '../../domain/narration.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../../speech/native_speaker.dart'
    if (dart.library.js_interop) '../../speech/web_speaker.dart';
import '../../speech/online.dart';
import '../../speech/speaker.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../front/couch/trailer.dart' show HomeTrailer;
import '../i18n/language.dart';
import '../library_session.dart';
import '../licences.dart';
import '../reader_exit.dart';
import '../themes/tiles.dart';
import 'panes.dart';
import 'rows.dart';

class CouchSettings extends StatefulWidget {
  const CouchSettings(
    this.session, {
    required this.leave,
    this.speaker,
    super.key,
  });
  final LibrarySession session;
  final VoidCallback leave;
  final Speaker? speaker;

  @override
  State<CouchSettings> createState() => _CouchSettingsState();
}

typedef _Pick = ({
  String title,
  String? note,
  Map<String, String> choices,
  String now,
  void Function(String value) choose,
});

class _CouchSettingsState extends State<CouchSettings> {
  late final Speaker _speaker = widget.speaker ?? makeSpeaker();
  late final Future<Discovery> _home = widget.session.home;
  final _rows = <String, FocusNode>{};
  List<SpeechVoice> _voices = const [];
  Iterable<String> _fonts = const [];
  String? _picking;
  String? _note;

  @override
  void initState() {
    super.initState();
    unawaited(_listVoices());
    unawaited(
      widget.session.fonts.ensure().then((library) {
        if (mounted) setState(() => _fonts = library.families.keys);
      }, onError: (Object _) {}),
    );
  }

  @override
  void dispose() {
    _speaker.dispose();
    for (final node in _rows.values) {
      node.dispose();
    }
    super.dispose();
  }

  Future<void> _listVoices() async {
    try {
      final all = await _speaker.voices();
      if (!mounted) return;
      final spoken = Localizations.localeOf(context).languageCode;
      setState(() {
        _voices = [
          for (final voice in all)
            if (voice.language.toLowerCase().startsWith(spoken)) voice,
        ];
      });
    } on Object catch (_) {}
  }

  FocusNode _node(String key) =>
      _rows.putIfAbsent(key, () => FocusNode(debugLabel: 'Settings $key'));

  void _change(void Function(ReadingSettings settings) change) =>
      StyleScope.of(context)!.change(change);

  Map<String, _Pick> _picks(BuildContext context, ReadingSettings look) {
    final words = context.words;
    final sizes = {
      '0.92': words.settingsSizeSmall,
      '1.0': words.settingsSizeMedium,
      '1.2': words.settingsSizeLarge,
      '1.35': words.settingsSizeLarger,
    };
    double off(String size) => (double.parse(size) - look.scale).abs();
    final size = sizes.keys.reduce((a, b) => off(b) < off(a) ? b : a);
    final rate = look.rate;
    String times(double n) =>
        n == 1 ? words.settingsSpeedNormal : words.figures('$n×');
    return {
      'theme': (
        title: words.couchTheme,
        note: words.couchThemeNote,
        choices: {
          for (final theme in PageTheme.values)
            theme.name: themeName(words, theme),
        },
        now: look.theme.name,
        choose: (v) =>
            _change((s) => s.chooseTheme(PageTheme.values.byName(v))),
      ),
      'size': (
        title: words.settingsTextSize,
        note: words.couchSizeNote,
        choices: sizes,
        now: size,
        choose: (v) => _change((s) => s.choose('textScale', v)),
      ),
      'font': (
        title: words.settingsTypeface,
        note: words.couchFontNote,
        choices: {
          'newsreader': 'Newsreader',
          'inter': 'Inter',
          for (final name in _fonts) 'font:$name': name,
        },
        now: look.font,
        choose: (v) => _change((s) => s.choose('font', v)),
      ),
      'focus': (
        title: words.couchFocusSpeed,
        note: words.couchFocusNote,
        choices: {
          for (final n in look.speeds) '$n': words.settingsWordsAMinute(n),
        },
        now: '${look.speeds[look.speedIndex]}',
        choose: (v) => _change((s) => s.choose('focusWpm', v)),
      ),
      'listen': (
        title: words.couchListenSpeed,
        note: words.couchListenNote,
        choices: {for (final n in listenRates) '$n': times(n)},
        now: '${listenRates.contains(rate) ? rate : 1.0}',
        choose: (v) => _change((s) => s.setRate(double.parse(v))),
      ),
      if (_voices.length > 1)
        'voice': (
          title: words.couchVoice,
          note: words.couchVoiceNote,
          choices: {
            '': words.couchVoiceUsual,
            for (final voice in _voices)
              voice.id: switch (_speaker) {
                final OnlineSpeaker engine when engine.online(voice.id) =>
                  '${voice.name} · ${words.onlineMark}',
                _ => voice.name,
              },
          },
          now: _voices.any((v) => v.id == look.voice) ? look.voice! : '',
          choose: _hear,
        ),
      'language': (
        title: words.languageTitle,
        note: words.languageNote,
        choices: {
          deviceLanguage: words.languageDevice,
          'en': 'English',
          'es': 'Español',
        },
        now: look.language,
        choose: (v) => unawaited(
          StyleScope.of(context)!.chooseLanguage(widget.session.account, v),
        ),
      ),
    };
  }

  void _hear(String id) {
    final voice = id.isEmpty ? null : id;
    _change((s) => s.setVoice(voice));
    final rate = StyleScope.of(context)!.settings.rate ?? 1;
    unawaited(
      _speaker
          .speak(context.words.settingsVoiceSampleText, rate, voice, (_, _) {})
          .then<void>((_) {}, onError: (Object _) {}),
    );
  }

  void _pick(String key) => setState(() => _picking = key);

  void _back() {
    final left = _picking;
    _speaker.stop();
    setState(() => _picking = null);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _rows[left]?.requestFocus(),
    );
  }

  void _tell(String? note, bool focused) {
    if (focused && note != _note) setState(() => _note = note);
  }

  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final picks = _picks(context, style.settings);
    final picking = picks[_picking];
    return PopScope<void>(
      canPop: picking == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) _back();
      },
      child: Scaffold(
        body: SafeArea(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(
                child: _Beside(
                  title: picking?.title ?? context.words.settingsTitle,
                  note: picking == null ? _note : picking.note,
                  look: style.settings,
                ),
              ),
              const SizedBox(width: 110),
              SizedBox(
                width: 820,
                child: CouchScroll(
                  child: picking == null
                      ? _all(context, style.settings, picks)
                      : _choices(picking),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _choices(_Pick pick) => ListView(
    key: ValueKey(_picking),
    padding: EdgeInsets.only(top: 78, bottom: CouchScroll.foot(context)),
    children: [
      for (final MapEntry(:key, :value) in pick.choices.entries)
        _Pill(
          value,
          () => pick.choose(key),
          chosen: key == pick.now,
          first: key == pick.now,
        ),
    ],
  );

  Widget _all(
    BuildContext context,
    ReadingSettings look,
    Map<String, _Pick> picks,
  ) {
    final words = context.words;
    Widget pick(String key) {
      final it = picks[key]!;
      return _Pill(
        it.title,
        () => _pick(key),
        value: it.choices[it.now] ?? '',
        trailing: Icons.chevron_right,
        focusNode: _node(key),
        focusChanged: (on) => _tell(it.note, on),
        first: key == 'theme' && _rows.length == 1,
      );
    }

    Widget turn(
      String key,
      String title,
      String note, {
      required bool on,
      required void Function(ReadingSettings s, bool on) change,
    }) => _Pill(
      title,
      () => _change((s) => change(s, !on)),
      value: on ? words.commonOn : words.commonOff,
      focusNode: _node(key),
      focusChanged: (focused) => _tell(note, focused),
    );

    final still = AccessScope.of(context)?.platformMotion == true;
    return ListView(
      key: const PageStorageKey('Settings'),
      padding: EdgeInsets.only(top: 52, bottom: CouchScroll.foot(context)),
      children: [
        couchLabel(words.couchSettingsLook),
        pick('theme'),
        pick('size'),
        pick('font'),
        pick('language'),
        if (widget.session.trailers.any)
          turn(
            HomeTrailer.choice,
            words.couchTrailers,
            words.couchTrailersNote,
            on: look.chrome.enabled(HomeTrailer.choice),
            change: (s, on) =>
                s.setChrome(s.chrome.change(HomeTrailer.choice, on)),
          ),
        couchLabel(words.settingsFocusListen),
        pick('focus'),
        pick('listen'),
        if (picks.containsKey('voice')) pick('voice'),
        couchLabel(words.settingsSectionAccessibility),
        turn(
          'contrast',
          words.settingsIncreaseContrast,
          words.settingsIncreaseContrastNote,
          on: look.appearance == Appearance.contrast,
          change: (s, on) =>
              s.chooseAppearance(on ? Appearance.contrast : Appearance.dark),
        ),
        turn(
          'bold',
          words.settingsBoldText,
          words.settingsBoldTextNote,
          on: look.enabled('bold'),
          change: (s, on) => s.toggle('bold', on),
        ),
        turn(
          'motion',
          words.settingsReduceMotion,
          still
              ? words.settingsReduceMotionSystem
              : words.settingsReduceMotionNote,
          on: still || look.enabled('motion'),
          change: (s, on) => still ? null : s.toggle('motion', on),
        ),
        couchLabel(words.settingsThisTv),
        FutureBuilder(
          future: _home,
          builder: (context, home) => Column(
            children: [
              _Fact(
                words.couchTvName,
                home.data?.deviceName ?? widget.session.reader.name,
              ),
              _Fact(words.couchReader, home.data?.readerName ?? ''),
              _Fact(words.couchServer, look.serverName),
            ],
          ),
        ),
        _Pill(
          words.clientDisconnectTV,
          () => unawaited(signOutReader(context, widget.session, widget.leave)),
          focusNode: _node('leave'),
          focusChanged: (on) => _tell(words.couchLinkedNote, on),
        ),
        couchLabel(words.settingsSectionAbout),
        _Fact(words.couchVersion, appLabel),
        _Pill(
          words.clientOpenSourceLicenses,
          () => showLicences(context),
          trailing: Icons.chevron_right,
          focusNode: _node('licences'),
          focusChanged: (on) => _tell(words.couchLicencesNote, on),
        ),
      ],
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill(
    this.title,
    this.run, {
    this.value,
    this.trailing,
    this.chosen = false,
    this.first = false,
    this.focusNode,
    this.focusChanged,
  });
  final String title;
  final VoidCallback run;
  final String? value;
  final IconData? trailing;
  final bool chosen, first;
  final FocusNode? focusNode;
  final ValueChanged<bool>? focusChanged;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 12),
    child: CouchRow(
      title,
      run,
      value: value,
      trailing: trailing,
      chosen: chosen,
      first: first,
      filled: true,
      focusNode: focusNode,
      focusChanged: focusChanged,
    ),
  );
}

class _Fact extends StatelessWidget {
  const _Fact(this.name, this.value);
  final String name;
  final String value;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: Padding(
      padding: const EdgeInsets.symmetric(
        horizontal: CouchRow.inset,
        vertical: 14,
      ),
      child: Row(
        spacing: 24,
        children: [
          Expanded(child: text(name, CouchText.body)),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 460),
            child: text(
              value,
              CouchText.body,
              color: muted,
              lines: 2,
              align: TextAlign.end,
            ),
          ),
        ],
      ),
    ),
  );
}

class _Beside extends StatelessWidget {
  const _Beside({required this.title, required this.note, required this.look});
  final String title;
  final String? note;
  final ReadingSettings look;

  @override
  Widget build(BuildContext context) {
    final page = PageTone.from(context, look);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        couchTitle(title),
        gap(36),
        AnimatedContainer(
          duration: motion(context, 200),
          padding: const EdgeInsets.all(44),
          decoration: BoxDecoration(
            color: page.background,
            borderRadius: BorderRadius.circular(UiCorner.group),
            border: Border.all(
              color: Tones.of(context).ink.withValues(alpha: .12),
            ),
          ),
          child: Text(
            context.words.settingsPreviewText,
            style: type(
              36 * look.scale,
              book: look.serif,
              color: page.ink,
              height: 1.45,
            ),
          ),
        ),
        gap(30),
        if (note case final line?)
          text(line, CouchText.small, color: muted, height: 1.45),
        const Spacer(),
        text(
          context.words.couchSettingsElsewhere,
          CouchText.small,
          color: muted,
          height: 1.4,
        ),
      ],
    );
  }
}
