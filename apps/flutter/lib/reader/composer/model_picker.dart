import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../domain/chat_models.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'desk.dart';
import 'panels.dart';

typedef PickedModel = ({Model? model, bool connect});

Future<PickedModel?> pickModel(
  BuildContext context,
  ChatModels models,
  ModelId? current, {
  ValueNotifier<ThinkingLevel>? thinking,
  Listenable? leaving,
}) async {
  final navigator = Navigator.of(context);
  final route = _PickerRoute(
    models,
    current,
    thinking,
    reduced: motion(context, 1),
    close: context.words.composerCloseAdd,
  );
  void leave() {
    if (route.isActive) navigator.removeRoute(route);
  }

  leaving?.addListener(leave);
  try {
    return await navigator.push(route);
  } finally {
    leaving?.removeListener(leave);
  }
}

class _PickerRoute extends PopupRoute<PickedModel> {
  _PickerRoute(
    this.models,
    this.current,
    this.thinking, {
    required this.reduced,
    required this.close,
  });
  final ChatModels models;
  final ModelId? current;
  final ValueNotifier<ThinkingLevel>? thinking;
  final Duration reduced;
  final String close;

  @override
  Color? get barrierColor => const Color(0x38000000);
  @override
  bool get barrierDismissible => true;
  @override
  String get barrierLabel => close;
  @override
  Duration get transitionDuration =>
      reduced == Duration.zero ? reduced : const Duration(milliseconds: 340);
  @override
  Duration get reverseTransitionDuration =>
      reduced == Duration.zero ? reduced : const Duration(milliseconds: 180);

  @override
  Widget buildPage(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondary,
  ) {
    final view = MediaQuery.of(context);
    final room = view.size.height - view.padding.top - view.viewInsets.bottom;
    return Align(
      alignment: Alignment.topCenter,
      child: Padding(
        padding: EdgeInsets.fromLTRB(20, view.padding.top + 58, 20, 0),
        child: AnimatedBuilder(
          animation: animation,
          builder: (context, child) {
            final leaving = animation.status == AnimationStatus.reverse;
            final t = leaving
                ? Curves.easeIn.transform(animation.value)
                : const Cubic(.26, 1.24, .4, 1).transform(animation.value);
            return Transform.scale(
              scale: .5 + .5 * t,
              alignment: const Alignment(0, -1.06),
              child: Opacity(
                opacity: (animation.value * 2.4).clamp(0.0, 1.0),
                child: child,
              ),
            );
          },
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: 380, maxHeight: room * .8),
            child: PanelGlass(_Picker(models, current, thinking)),
          ),
        ),
      ),
    );
  }
}

class _Picker extends StatefulWidget {
  const _Picker(this.models, this.current, this.thinking);
  final ChatModels models;
  final ModelId? current;
  final ValueNotifier<ThinkingLevel>? thinking;

  @override
  State<_Picker> createState() => _PickerState();
}

class _PickerState extends State<_Picker> {
  static const few = 5;
  final search = TextEditingController();
  final open = <String>{};
  ChatModels get models => widget.models;

  late final List<ModelId> latest = [
    ?widget.current,
    ...models.recent.where((id) => id != widget.current),
  ];

  @override
  void dispose() {
    search.dispose();
    super.dispose();
  }

  int _age(ModelId id) {
    final at = latest.indexOf(id);
    return at < 0 ? latest.length : at;
  }

  List<T> _ordered<T>(Iterable<T> values, int Function(T) age) {
    final rows = values.indexed.toList()
      ..sort((a, b) {
        final by = age(a.$2).compareTo(age(b.$2));
        return by == 0 ? a.$1.compareTo(b.$1) : by;
      });
    return [for (final row in rows) row.$2];
  }

  void choose(Model model) {
    Haptics.select();
    Navigator.pop(context, (model: model, connect: false));
  }

  void connect() => Navigator.pop(context, (model: null, connect: true));

  @override
  Widget build(BuildContext context) {
    final accounts = _ordered(
      models.accounts,
      (account) => account.models.fold(
        latest.length + (account.models.any((m) => m.enabled) ? 0 : 1),
        (best, m) => _age(m.id) < best ? _age(m.id) : best,
      ),
    );
    final many = accounts.any((a) => a.models.length > 20);
    final words = search.text.toLowerCase().trim().split(RegExp(r'\s+'))
      ..removeWhere((word) => word.isEmpty);
    final rows = <Widget>[
      for (final account in accounts) ..._account(account, words),
    ];
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (many)
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 14, 18, 2),
            child: TextField(
              controller: search,
              onChanged: (_) => setState(() {}),
              style: type(17, color: Tones.of(context).ink),
              cursorColor: Tones.of(context).accent,
              decoration: InputDecoration(
                isCollapsed: true,
                filled: false,
                border: InputBorder.none,
                enabledBorder: InputBorder.none,
                focusedBorder: InputBorder.none,
                hintText: context.words.composerFindModel,
                hintStyle: type(17, color: Tones.of(context).secondary),
              ),
            ),
          ),
        Flexible(
          child: ListView(
            shrinkWrap: true,
            padding: const EdgeInsets.only(top: 6, bottom: 8),
            children: [
              if (rows.isEmpty)
                Padding(
                  padding: const EdgeInsets.all(18),
                  child: text(context.words.composerNoModel, 16, color: muted),
                ),
              ...rows,
              if (words.isEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: InkWell(
                    onTap: connect,
                    splashColor: Colors.transparent,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 18,
                        vertical: 13,
                      ),
                      child: Row(
                        children: [
                          SizedBox(
                            width: 20,
                            child: WpGlyph(
                              Icons.add_rounded,
                              size: 20,
                              color: Tones.of(context).accent,
                            ),
                          ),
                          gap(12),
                          Expanded(
                            child: text(
                              context.words.composerAddAccount,
                              17,
                              tracking: -.2,
                              color: Tones.of(context).accent,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Iterable<Widget> _account(ModelAccount account, List<String> words) {
    final ready = account.models.where((m) => m.enabled);
    if (account.models.isEmpty) return const [];
    final found = words.isEmpty
        ? _ordered(ready, (m) => _age(m.id))
        : ready.where((m) => m.matches(words)).toList();
    if (words.isNotEmpty && found.isEmpty) return const [];
    final whole = words.isNotEmpty || open.contains(account.id);
    final shown = whole || found.length <= few + 1
        ? found.take(80).toList()
        : found.take(few).toList();
    return [
      _heading(account, signedIn: ready.isNotEmpty),
      for (final model in shown)
        _ModelRow(
          model,
          chosen: model.id == widget.current,
          thinking: widget.thinking,
          run: () => choose(model),
        ),
      if (shown.length < found.length && !whole)
        InkWell(
          onTap: () => setState(() => open.add(account.id)),
          splashColor: Colors.transparent,
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(50, 11, 18, 11),
            child: text(
              context.words.composerAllFrom(account.label, found.length),
              16,
              color: Tones.of(context).accent,
            ),
          ),
        ),
    ];
  }

  Widget _heading(ModelAccount account, {required bool signedIn}) {
    final tone = Tones.of(context);
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(18, 6, 10, 0),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 38),
        child: Row(
          children: [
            SizedBox(
              width: 20,
              child: DefaultTextStyle(
                style: TextStyle(color: tone.ink),
                child:
                    ProviderMark.of(
                      account.provider,
                    )?.glyph(18, tinted: true) ??
                    WpGlyph(
                      Icons.auto_awesome_outlined,
                      size: 18,
                      color: tone.secondary,
                    ),
              ),
            ),
            gap(12),
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  account.label,
                  15,
                  weight: FontWeight.w500,
                  color: muted,
                ),
              ),
            ),
            if (!signedIn)
              Press(
                '${context.words.composerSignIn}, ${account.label}',
                connect,
                SizedBox(
                  height: 44,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                    child: Center(
                      child: text(
                        context.words.composerSignIn,
                        16,
                        weight: FontWeight.w500,
                        color: tone.accent,
                      ),
                    ),
                  ),
                ),
                grow: false,
              ),
          ],
        ),
      ),
    );
  }
}

class _ModelRow extends StatelessWidget {
  const _ModelRow(
    this.model, {
    required this.chosen,
    required this.run,
    this.thinking,
  });
  final Model model;
  final bool chosen;
  final VoidCallback run;
  final ValueNotifier<ThinkingLevel>? thinking;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final about = model.description;
    return Semantics(
      selected: chosen,
      child: InkWell(
        onTap: run,
        splashColor: Colors.transparent,
        highlightColor: tone.ink.withValues(alpha: .08),
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(50, 8, 18, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          model.label,
                          17,
                          tracking: -.2,
                          height: 1.22,
                          weight: chosen ? FontWeight.w600 : null,
                        ),
                        if (about != null)
                          text(about, 15, color: muted, height: 1.28, lines: 2),
                      ],
                    ),
                  ),
                  if (chosen) ...[
                    gap(10),
                    WpGlyph(Icons.check, size: 19, color: tone.accent),
                  ],
                ],
              ),
              if (thinking case final level?
                  when chosen && model.reasoning) ...[
                gap(10),
                ThinkingControl(level),
                gap(4),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class ThinkingControl extends StatelessWidget {
  const ThinkingControl(this.level, {super.key});
  final ValueNotifier<ThinkingLevel> level;

  static String nameOf(ReaderStrings words, ThinkingLevel level) =>
      switch (level) {
        ThinkingLevel.faster => words.composerFaster,
        ThinkingLevel.balanced => words.composerBalanced,
        ThinkingLevel.deeper => words.composerDeeper,
      };

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    const levels = ThinkingLevel.values;
    final tall = MediaQuery.textScalerOf(context).scale(15) + 19;
    return ValueListenableBuilder(
      valueListenable: level,
      builder: (context, current, _) => Semantics(
        container: true,
        label: context.words.composerThinkingLevel,
        child: Container(
          height: tall,
          decoration: BoxDecoration(
            color: tone.ink.withValues(alpha: .09),
            borderRadius: BorderRadius.circular(tall / 2),
          ),
          child: Stack(
            children: [
              AnimatedAlign(
                duration: motion(context, 260),
                curve: const Cubic(.3, 1.2, .4, 1),
                alignment: AlignmentDirectional(current.index - 1.0, 0),
                child: FractionallySizedBox(
                  widthFactor: 1 / levels.length,
                  child: Container(
                    margin: const EdgeInsets.all(2.5),
                    decoration: BoxDecoration(
                      color: tone == Tones.paper
                          ? Colors.white
                          : tone.ink.withValues(alpha: .2),
                      borderRadius: BorderRadius.circular(tall / 2),
                    ),
                  ),
                ),
              ),
              Row(
                children: [
                  for (final each in levels)
                    Expanded(
                      child: Semantics(
                        button: true,
                        selected: each == current,
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: () {
                            Haptics.select();
                            level.value = each;
                          },
                          child: Center(
                            child: FittedBox(
                              fit: BoxFit.scaleDown,
                              child: text(
                                nameOf(context.words, each),
                                15,
                                weight: each == current
                                    ? FontWeight.w600
                                    : FontWeight.w400,
                                tracking: -.1,
                                lines: 1,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
