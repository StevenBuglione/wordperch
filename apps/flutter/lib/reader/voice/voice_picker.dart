import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show PointerDeviceKind;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../i18n/language_names.dart';
import '../live/beat.dart';
import '../live/motion.dart';
import '../live/orb.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'live.dart';
import 'sampler.dart';
import 'voice_colors.dart';

const _settle = Duration(milliseconds: 450);
const _orb = 138.0, _tall = 224.0;

class VoicePicker extends StatefulWidget {
  const VoicePicker(
    this.agent,
    this.current, {
    required this.browse,
    required this.use,
    this.sampler,
    super.key,
  });
  final VoiceAgentInfo agent;
  final String? current;
  final ValueChanged<String?> browse;
  final VoidCallback? use;
  final VoiceSampler? sampler;
  @override
  State<VoicePicker> createState() => _VoicePickerState();
}

class _VoicePickerState extends State<VoicePicker> {
  late int page = _of(widget.current);
  PageController? pages;
  double fraction = 0;
  Timer? settled, keeping;
  bool hearing = false;
  final orbs = <int, LiveMotion>{};
  late final beat = Beat(_tick, () => still || !_moves ? 30 : 60);
  bool still = false, ticks = true;
  ScrollPosition? scroll;

  List<SpeechVoice> get voices => widget.agent.voices;
  SpeechVoice get shown => voices[page.clamp(0, voices.length - 1)];

  int _of(String? id) {
    final found = voices.indexWhere((voice) => voice.id == id);
    return found < 0 ? 0 : found;
  }

  double get position =>
      (pages?.hasClients ?? false) && pages!.position.haveDimensions
      ? pages!.page ?? page.toDouble()
      : page.toDouble();

  bool get _moves =>
      position != position.roundToDouble() || (orbs[page]?.lively ?? false);

  LiveMotion orb(int at) =>
      orbs[at] ??= LiveMotion(voiceColors(widget.agent, voices[at].id))
        ..advance(3 + at * 1.3, LivePhase.listening, input: 0, output: 0);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    still = MediaQuery.disableAnimationsOf(context);
    final around = Scrollable.maybeOf(context)?.position;
    if (around != scroll) {
      scroll?.removeListener(_drive);
      scroll = around?..addListener(_drive);
    }
    ticks =
        TickerMode.valuesOf(context).enabled &&
        (ModalRoute.isCurrentOf(context) ?? true);
    WidgetsBinding.instance.addPostFrameCallback((_) => _drive());
  }

  void _drive() {
    if (!mounted) return;
    final box = context.findRenderObject();
    final seen =
        ticks &&
        box is RenderBox &&
        box.hasSize &&
        (Offset.zero & MediaQuery.sizeOf(context)).overlaps(
          box.localToGlobal(Offset.zero) & Size(box.size.width, _tall),
        );
    seen ? beat.start() : beat.stop();
  }

  bool _tick(Duration since) {
    final seconds = math.min(since.inMicroseconds / 1e6, .05);
    final sampler = widget.sampler;
    var moved = false;
    for (final MapEntry(key: at, value: orb) in orbs.entries) {
      final id = VoiceSampler.key(widget.agent, voices[at].id);
      final busy = sampler?.playing == id || sampler?.loading == id;
      final near = !still && (position - at).abs() < 1;
      if (!near && !busy && orb.level == 0) continue;
      orb.still = still;
      moved |= orb.advance(
        seconds,
        sampler?.playing == id
            ? LivePhase.speaking
            : sampler?.loading == id
            ? LivePhase.thinking
            : LivePhase.listening,
        input: 0,
        output: sampler?.playing == id ? sampler!.level : 0,
      );
    }
    return moved;
  }

  @override
  void dispose() {
    beat.stop();
    scroll?.removeListener(_drive);
    for (final orb in orbs.values) {
      orb.dispose();
    }
    settled?.cancel();
    if (keeping?.isActive ?? false) {
      keeping!.cancel();
      widget.use?.call();
    }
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
    Haptics.selection();
    setState(() => page = next);
    widget.browse(shown.id);
    keeping?.cancel();
    if (widget.use != null) keeping = Timer(_settle, () => widget.use?.call());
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
        shown.id,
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

  String name(SpeechVoice voice) => voice.name_;

  Future<void> all() async {
    settled?.cancel();
    hearing = false;
    widget.sampler?.stop();
    final picked = await showPanel<int>(
      context,
      _AllVoices(widget.agent, page, name),
    );
    if (picked != null && mounted) go(picked);
  }

  Widget _face(int at) => AnimatedBuilder(
    animation: Listenable.merge([pages, widget.sampler]),
    builder: (context, _) {
      final w = context.words;
      final voice = voices[at];
      final sampler = widget.sampler;
      final id = VoiceSampler.key(widget.agent, voice.id);
      final away = (position - at).abs().clamp(0.0, 1.0);
      final face = Transform.scale(
        scale: 1 - .3 * away,
        child: Opacity(
          opacity: 1 - .3 * away,
          child: _Face(
            orb(at),
            hears: sampler != null,
            shows: 1 - 2 * away,
            playing: sampler?.playing == id,
            loading: sampler?.loading == id,
          ),
        ),
      );
      if (sampler == null && at == page) {
        return Semantics(label: name(voice), child: face);
      }
      return Press(
        sampler == null || at != page
            ? name(voice)
            : sampler.active
            ? w.voicePickStop(name(voice))
            : w.voicePickHear(name(voice)),
        () => tapped(at),
        face,
        radius: 76,
      );
    },
  );

  Widget _carousel() => LayoutBuilder(
    builder: (context, size) {
      _fit(size.maxWidth);
      final edge = Tones.of(context).ink;
      return SizedBox(
        height: _tall,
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

  Widget _words(SpeechVoice voice) {
    final about = [
      ?voice.description,
      ?voiceLanguage(context.words, voices, voice),
    ];
    return Column(
      children: [
        text(
          name(voice),
          26,
          bold: true,
          tracking: -.5,
          align: TextAlign.center,
          phone: PhoneText.heading,
          heading: true,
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
    final using = voice.id == widget.current;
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
                    if (widget.use != null) ...[
                      gap(8),
                      AnimatedSwitcher(
                        duration: motion(context, 180),
                        child: using
                            ? _Using(w.voicePickInUse)
                            : const SizedBox(key: ValueKey('use'), height: 50),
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
  const _Face(
    this.lit, {
    required this.hears,
    required this.shows,
    required this.playing,
    required this.loading,
  });
  final LiveMotion lit;
  final double shows;
  final bool hears, playing, loading;
  @override
  Widget build(BuildContext context) {
    const glyph = Color(0xff1c1c1e);
    return SizedBox.square(
      dimension: _orb,
      child: Stack(
        alignment: Alignment.center,
        clipBehavior: Clip.none,
        children: [
          LiveOrb(lit, size: _orb),
          if (hears)
            AnimatedOpacity(
              opacity: playing ? 0 : shows.clamp(0.0, 1.0),
              duration: shows == 1 ? motion(context, 160) : Duration.zero,
              child: Container(
                width: 52,
                height: 52,
                alignment: Alignment.center,
                decoration: const BoxDecoration(
                  shape: BoxShape.circle,
                  color: Color(0xebffffff),
                ),
                child: loading
                    ? const SizedBox.square(
                        dimension: 24,
                        child: CircularProgressIndicator(
                          strokeWidth: 2.5,
                          color: glyph,
                        ),
                      )
                    : const WpGlyph(
                        Icons.play_arrow_rounded,
                        size: 28,
                        color: glyph,
                      ),
              ),
            ),
        ],
      ),
    );
  }
}

class _AllVoices extends StatelessWidget {
  const _AllVoices(this.agent, this.at, this.name);
  final VoiceAgentInfo agent;
  List<SpeechVoice> get voices => agent.voices;
  final int at;
  final String Function(SpeechVoice) name;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        header: true,
        child: text(
          context.words.voicePickAll,
          23,
          tracking: -.6,
          bold: true,
          phone: PhoneText.heading,
        ),
      ),
      gap(16),
      PhoneGroup([
        for (final (i, voice) in voices.indexed)
          PhoneRow(
            name(voice),
            subtitle: voice.description,
            leading: OrbDot(voiceColors(agent, voice.id), size: 28),
            value: voiceLanguage(context.words, voices, voice),
            disclosure: false,
            selected: i == at,
            trailing: PhoneCheck(i == at),
            onTap: () => Navigator.pop(context, i),
          ),
      ], elevated: true),
    ],
  );
}
