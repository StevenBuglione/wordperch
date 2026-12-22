import 'dart:async';
import 'dart:ui' show PointerDeviceKind;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'sampler.dart';
import 'wave.dart';

const _settle = Duration(milliseconds: 450);

class VoicePicker extends StatefulWidget {
  const VoicePicker(
    this.agent,
    this.current, {
    required this.browse,
    required this.use,
    this.primary = true,
    this.sampler,
    super.key,
  });
  final VoiceAgentInfo agent;
  final String? current;
  final ValueChanged<String?> browse;
  final VoidCallback? use;
  final VoiceSampler? sampler;
  final bool primary;
  @override
  State<VoicePicker> createState() => _VoicePickerState();
}

class _VoicePickerState extends State<VoicePicker> {
  late int page = _of(widget.current);
  PageController? pages;
  double fraction = 0;
  Timer? settled;
  bool hearing = false;

  List<SpeechVoice?> get voices => [null, ...widget.agent.voices];
  SpeechVoice? get shown => voices[page.clamp(0, voices.length - 1)];

  int _of(String? id) {
    final found = voices.indexWhere((voice) => voice?.id == id);
    return found < 0 ? 0 : found;
  }

  @override
  void dispose() {
    settled?.cancel();
    pages?.dispose();
    super.dispose();
  }

  void _fit(double width) {
    final wanted = (172 / width).clamp(.3, .62);
    if (pages != null && (wanted - fraction).abs() < .01) return;
    final old = pages;
    fraction = wanted;
    pages = PageController(initialPage: page, viewportFraction: wanted);
    if (old != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    }
  }

  void go(int next) {
    if (next < 0 || next >= voices.length || next == page) return;
    final motionless = MediaQuery.disableAnimationsOf(context);
    if (motionless || (next - page).abs() > 3) {
      pages?.jumpToPage(next);
    } else {
      unawaited(
        pages?.animateToPage(
          next,
          duration: motion(context, 280),
          curve: Curves.easeOutCubic,
        ),
      );
    }
  }

  void arrived(int next) {
    Haptics.select();
    setState(() => page = next);
    widget.browse(shown?.id);
    final sampler = widget.sampler;
    settled?.cancel();
    if (sampler == null || !hearing) return;
    sampler.stop();
    settled = Timer(_settle, hear);
  }

  void hear() {
    if (!mounted) return;
    settled?.cancel();
    unawaited(
      widget.sampler?.hear(
        widget.agent,
        shown?.id,
        Localizations.localeOf(context).toLanguageTag(),
      ),
    );
  }

  void tapped(int at) {
    if (at != page) return go(at);
    final sampler = widget.sampler;
    if (sampler == null) return;
    settled?.cancel();
    hearing = !sampler.active;
    if (hearing) {
      hear();
    } else {
      sampler.stop();
    }
  }

  String name(SpeechVoice? voice) => voice?.name_ ?? context.words.voiceOwn;

  Future<void> all() async {
    settled?.cancel();
    hearing = false;
    widget.sampler?.stop();
    final picked = await showPanel<int>(
      context,
      _AllVoices(voices, page, name),
    );
    if (picked != null && mounted) go(picked);
  }

  Widget _face(int at) => AnimatedBuilder(
    animation: Listenable.merge([pages, widget.sampler]),
    builder: (context, _) {
      final w = context.words;
      final voice = voices[at];
      final sampler = widget.sampler;
      final id = VoiceSampler.key(widget.agent, voice?.id);
      final position = pages!.hasClients && pages!.position.haveDimensions
          ? pages!.page ?? page.toDouble()
          : page.toDouble();
      final away = (position - at).abs().clamp(0.0, 1.0);
      return Press(
        sampler == null || at != page
            ? name(voice)
            : sampler.active
            ? w.voicePickStop(name(voice))
            : w.voicePickHear(name(voice)),
        () => tapped(at),
        Transform.scale(
          scale: 1 - .26 * away,
          child: Opacity(
            opacity: 1 - .55 * away,
            child: _Face(
              playing: sampler?.playing == id,
              loading: sampler?.loading == id,
              hears: sampler != null,
              chosen: widget.use != null && voice?.id == widget.current,
            ),
          ),
        ),
        radius: 76,
      );
    },
  );

  Widget _carousel() => LayoutBuilder(
    builder: (context, size) {
      _fit(size.maxWidth);
      final edge = Tones.of(context).ink;
      return SizedBox(
        height: 164,
        child: ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (bounds) => LinearGradient(
            colors: [
              edge.withValues(alpha: 0),
              edge.withValues(alpha: 1),
              edge.withValues(alpha: 1),
              edge.withValues(alpha: 0),
            ],
            stops: const [0, .12, .88, 1],
          ).createShader(bounds),
          child: ScrollConfiguration(
            behavior: ScrollConfiguration.of(context).copyWith(
              scrollbars: false,
              dragDevices: PointerDeviceKind.values.toSet(),
            ),
            child: PageView.builder(
              key: const ValueKey('voices'),
              controller: pages,
              itemCount: voices.length,
              onPageChanged: arrived,
              itemBuilder: (_, at) => Center(child: _face(at)),
            ),
          ),
        ),
      );
    },
  );

  Widget _words(SpeechVoice? voice) {
    final w = context.words;
    final about = [
      ?(voice == null ? w.voicePickOwnNote : voice.description),
      ?voice?.language,
    ];
    return Column(
      children: [
        text(
          name(voice),
          26,
          bold: true,
          tracking: -.5,
          align: TextAlign.center,
        ),
        gap(4),
        text(
          about.join(', '),
          PhoneType.row,
          color: muted,
          align: TextAlign.center,
        ),
      ],
    );
  }

  Widget _problem(Object problem) => Padding(
    padding: const EdgeInsets.only(top: 12),
    child: Semantics(
      liveRegion: true,
      child: text(
        problem is ApiFailure && problem.code.startsWith('intelligence_limit')
            ? context.words.voicePickLimit
            : problem is ApiFailure &&
                  problem.unavailable &&
                  !problem.code.startsWith('voice_')
            ? humanError(problem)
            : context.words.listenVoicesFailed,
        PhoneType.note,
        align: TextAlign.center,
      ),
    ),
  );

  Widget _step(String label, IconData icon, int to) {
    final able = to >= 0 && to < voices.length;
    return IconButton(
      tooltip: label,
      onPressed: able ? () => go(to) : null,
      iconSize: 22,
      constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
      icon: WpGlyph(
        icon,
        size: 22,
        color: Tones.of(context).ink.withValues(alpha: able ? .85 : .25),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final voice = shown;
    final using = voice?.id == widget.current;
    final place = w.voicePickAt('${page + 1}', '${voices.length}');
    return Padding(
      padding: const EdgeInsets.only(bottom: 26),
      child: Material(
        color: preferenceSurface(context),
        borderRadius: BorderRadius.circular(24),
        clipBehavior: Clip.antiAlias,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 18),
          child: Column(
            children: [
              Semantics(
                container: true,
                label: w.talkVoice,
                value: '${name(voice)}, $place',
                increasedValue: page + 1 < voices.length
                    ? name(voices[page + 1])
                    : null,
                decreasedValue: page > 0 ? name(voices[page - 1]) : null,
                onIncrease: page + 1 < voices.length
                    ? () => go(page + 1)
                    : null,
                onDecrease: page > 0 ? () => go(page - 1) : null,
                child: _carousel(),
              ),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 20),
                child: Column(
                  children: [
                    gap(8),
                    _words(voice),
                    gap(8),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        _step(
                          w.voicePickPrevious,
                          Icons.arrow_back_ios_new_rounded,
                          page - 1,
                        ),
                        Flexible(
                          child: TextButton(
                            onPressed: all,
                            child: Semantics(
                              hint: w.voicePickAll,
                              child: text(
                                place,
                                PhoneType.note,
                                color: muted,
                                align: TextAlign.center,
                              ),
                            ),
                          ),
                        ),
                        _step(
                          w.voicePickNext,
                          Icons.arrow_forward_ios_rounded,
                          page + 1,
                        ),
                      ],
                    ),
                    if (widget.use case final use?) ...[
                      gap(8),
                      AnimatedSwitcher(
                        duration: motion(context, 180),
                        child: using
                            ? _Using(w.voicePickInUse)
                            : SizedBox(
                                key: const ValueKey('use'),
                                width: double.infinity,
                                child: action(
                                  voice == null
                                      ? w.voicePickOwn
                                      : w.voicePickUse(voice.name_),
                                  null,
                                  use,
                                  primary: widget.primary,
                                  size: 50,
                                ),
                              ),
                      ),
                    ],
                    if (widget.sampler case final sampler?)
                      ListenableBuilder(
                        listenable: sampler,
                        builder: (_, _) => sampler.problem == null
                            ? const SizedBox.shrink()
                            : _problem(sampler.problem!),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Using extends StatelessWidget {
  const _Using(this.label) : super(key: const ValueKey('using'));
  final String label;
  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 50),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: [
          const PhoneCheck(true),
          Flexible(child: text(label, PhoneType.row, bold: true)),
        ],
      ),
    ),
  );
}

class _Face extends StatelessWidget {
  const _Face({
    required this.playing,
    required this.loading,
    required this.hears,
    required this.chosen,
  });
  final bool playing, loading, hears, chosen;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Container(
      width: 148,
      height: 148,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: tone.ink.withValues(alpha: tone == Tones.contrast ? .14 : .065),
        border: Border.all(
          width: chosen ? 2.5 : 1,
          color: chosen ? tone.accent : tone.ink.withValues(alpha: .1),
        ),
      ),
      child: Stack(
        alignment: Alignment.center,
        children: [
          ClipOval(child: OverflowBox(maxWidth: 168, child: TalkWave(playing))),
          if (loading)
            SizedBox.square(
              dimension: 44,
              child: CircularProgressIndicator(
                strokeWidth: 2.5,
                color: tone.ink,
              ),
            )
          else if (hears)
            AnimatedOpacity(
              opacity: playing ? 0 : 1,
              duration: motion(context, 160),
              child: Container(
                width: 52,
                height: 52,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: tone.ink,
                ),
                child: WpGlyph(
                  Icons.play_arrow_rounded,
                  size: 28,
                  color: tone.raised,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _AllVoices extends StatelessWidget {
  const _AllVoices(this.voices, this.at, this.name);
  final List<SpeechVoice?> voices;
  final int at;
  final String Function(SpeechVoice?) name;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        header: true,
        child: text(context.words.voicePickAll, 23, tracking: -.6, bold: true),
      ),
      gap(16),
      PhoneGroup([
        for (final (i, voice) in voices.indexed)
          PhoneRow(
            name(voice),
            subtitle: voice == null
                ? context.words.voicePickOwnNote
                : voice.description,
            value: voice?.language,
            disclosure: false,
            selected: i == at,
            trailing: PhoneCheck(i == at),
            onTap: () => Navigator.pop(context, i),
          ),
      ], elevated: true),
    ],
  );
}
