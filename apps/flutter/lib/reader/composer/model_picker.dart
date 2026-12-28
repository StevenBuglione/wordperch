import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../domain/chat_models.dart';
import '../../domain/model_words.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/heard_focus.dart';
import '../../ui/hint_ink.dart';
import '../../ui/row_ring.dart';
import '../../ui/unbroken.dart';
import '../../ui/worded_end.dart';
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
  if (displayOf(context).mobile) {
    final picked = await _grow(context, models, current, thinking, leaving);
    _remember(models, current, picked);
    return picked;
  }
  final navigator = Navigator.of(context);
  final route = _PickerRoute(
    models,
    current,
    thinking,
    reduced: motion(context, 1),
  );
  void leave() {
    if (route.isActive) navigator.removeRoute(route);
  }

  leaving?.addListener(leave);
  try {
    final picked = await navigator.push(route);
    _remember(models, current, picked);
    return picked;
  } finally {
    leaving?.removeListener(leave);
  }
}

void _remember(ChatModels models, ModelId? current, PickedModel? picked) {
  if (current == null || (picked?.model?.id ?? current) == current) return;
  models.recent
    ..remove(current)
    ..insert(0, current);
}

Future<PickedModel?> _grow(
  BuildContext button,
  ChatModels models,
  ModelId? current,
  ValueNotifier<ThinkingLevel>? thinking,
  Listenable? leaving,
) => showGlassPopover<PickedModel>(
  button,
  dismiss: button.words.composerCloseAdd,
  origin: AlignmentDirectional.topCenter,
  width: 380,
  horizontalMargin: 20,
  scrolls: false,
  leaving: leaving,
  builder: (context) {
    final view = MediaQuery.of(context);
    final room = view.size.height - view.padding.top - view.viewInsets.bottom;
    return ConstrainedBox(
      constraints: BoxConstraints(maxHeight: room * .8),
      child: _Picker(models, current, thinking),
    );
  },
);

class _PickerRoute extends PopupRoute<PickedModel> {
  _PickerRoute(
    this.models,
    this.current,
    this.thinking, {
    required this.reduced,
  });
  final ChatModels models;
  final ModelId? current;
  final ValueNotifier<ThinkingLevel>? thinking;
  final Duration reduced;
  String _close = '';

  @override
  Color? get barrierColor => const Color(0x38000000);
  @override
  bool get barrierDismissible => true;
  @override
  String get barrierLabel => _close;
  @override
  Widget buildModalBarrier() => Builder(
    builder: (context) {
      _close = context.words.composerCloseAdd;
      return super.buildModalBarrier();
    },
  );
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
  static const searched = 12, listed = 80;
  final search = TextEditingController();
  MoreModels? inside;
  late final shelf = ModelShelf(widget.models, widget.current);

  @override
  void dispose() {
    search.dispose();
    super.dispose();
  }

  void choose(Model model) {
    Haptics.set();
    Navigator.pop(context, (model: model, connect: false));
  }

  void connect() => Navigator.pop(context, (model: null, connect: true));

  void turn(MoreModels? next) => setState(() {
    search.clear();
    inside = next;
  });

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: inside == null,
    onPopInvokedWithResult: (left, _) {
      if (!left) turn(null);
    },
    child: AnimatedSize(
      duration: motion(context, 240),
      curve: curve,
      alignment: Alignment.topCenter,
      child: switch (inside) {
        final service? => _service(service),
        null => _first(),
      },
    ),
  );

  Widget _first() {
    final w = context.words;
    ModelAccount? above;
    final rows = <Widget>[];
    for (final model in shelf.inUse) {
      if (above != null && above != model.owner) rows.add(_terms(above));
      rows.add(_row(model, marked: model.owner != above));
      above = model.owner;
    }
    if (above != null) rows.add(_terms(above));
    return ListView(
      key: const ValueKey('models'),
      shrinkWrap: true,
      padding: const EdgeInsets.symmetric(vertical: 8),
      children: [
        ...rows,
        if (rows.isNotEmpty) _line(),
        for (final service in shelf.more)
          if (service.models.isEmpty)
            _PlainRow(
              service.account.label,
              leading: _mark(service.account),
              trailing: text(
                w.composerSignIn,
                16,
                weight: FontWeight.w500,
                color: Tones.of(context).accent,
                phone: PhoneText.body,
              ),
              worded: true,
              label: '${w.composerSignIn}, ${service.account.label}',
              run: connect,
            )
          else
            _PlainRow(
              w.composerMoreFrom(service.account.label),
              leading: _mark(service.account),
              trailing: const WpGlyph(
                Icons.chevron_right,
                size: 18,
                color: muted,
              ),
              run: () => turn(service),
            ),
        _PlainRow(
          w.composerAddAccount,
          leading: WpGlyph(
            Icons.add_rounded,
            size: 20,
            color: Tones.of(context).accent,
          ),
          accent: true,
          run: connect,
        ),
      ],
    );
  }

  Widget _service(MoreModels service) {
    final words = search.text.toLowerCase().trim().split(RegExp(r'\s+'))
      ..removeWhere((word) => word.isEmpty);
    final found = service.models.where((model) => model.matches(words));
    return Column(
      key: ValueKey(service.account.id),
      mainAxisSize: MainAxisSize.min,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(4, 6, 48, 0),
          child: Row(
            children: [
              circle(
                context.words.appBack,
                Icons.arrow_back_ios_new,
                () => turn(null),
                flat: true,
              ),
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    service.account.label,
                    17,
                    weight: FontWeight.w600,
                    tracking: -.2,
                    lines: 2,
                    align: TextAlign.center,
                  ),
                ),
              ),
            ],
          ),
        ),
        _terms(service.account, named: false),
        if (service.models.length > searched) _find(),
        Flexible(
          child: ListView(
            shrinkWrap: true,
            padding: const EdgeInsets.only(top: 4, bottom: 8),
            children: [
              for (final model in found.take(listed)) _row(model),
              if (found.isEmpty)
                Padding(
                  padding: const EdgeInsets.all(18),
                  child: text(
                    context.words.composerNoModel,
                    16,
                    color: muted,
                    phone: PhoneText.second,
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _find() => Padding(
    padding: const EdgeInsets.fromLTRB(18, 8, 18, 8),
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
        hintStyle: type(17, color: hintInk(context)),
      ),
    ),
  );

  Widget _terms(ModelAccount account, {bool named = true}) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(50, 2, 18, 10),
    child: text(
      accountTerms(account, named: named),
      13,
      color: muted,
      height: 1.3,
      phone: PhoneText.note,
    ),
  );

  Widget _line() => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(50, 6, 18, 6),
    child: Divider(
      height: 1,
      color: Tones.of(context).ink.withValues(alpha: .12),
    ),
  );

  Widget _mark(ModelAccount account) => DefaultTextStyle(
    style: TextStyle(color: Tones.of(context).ink),
    child:
        ProviderMark.of(account.provider)?.glyph(18, tinted: true) ??
        const WpGlyph(Icons.auto_awesome_outlined, size: 18, color: muted),
  );

  Widget _row(Model model, {bool marked = false}) => _ModelRow(
    model,
    mark: marked ? _mark(model.owner) : null,
    chosen: model.id == widget.current,
    thinking: widget.thinking,
    run: () => choose(model),
  );
}

class _PlainRow extends StatelessWidget {
  const _PlainRow(
    this.title, {
    required this.leading,
    required this.run,
    this.trailing,
    this.label,
    this.accent = false,
    this.worded = false,
  });
  final String title;
  final String? label;
  final Widget leading;
  final Widget? trailing;
  final bool accent, worded;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: label ?? title,
    onTap: run,

    child: _face(context, below: worded && stacksRows(context)),
  );

  Widget _face(BuildContext context, {required bool below}) => HeardFocus(
    child: RowRing(
      (focused) => InkWell(
        onFocusChange: focused,
        onTap: run,
        splashColor: Colors.transparent,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 46),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
            child: Row(
              children: [
                SizedBox(width: 20, child: Center(child: leading)),
                gap(12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Unbroken.of(
                        context,
                        text(
                          title,
                          17,
                          tracking: -.2,
                          color: accent
                              ? Tones.of(context).accent
                              : Tones.of(context).ink,
                        ),
                      ),
                      if (below) EndBelow(trailing!),
                    ],
                  ),
                ),
                if (trailing case final trailing? when !below) ...[
                  gap(10),
                  trailing,
                ],
              ],
            ),
          ),
        ),
      ),
    ),
  );
}

String accountTerms(ModelAccount account, {required bool named}) => [
  if (named) account.label,
  account.cost,
  account.privacy,
].where((said) => said.isNotEmpty).map(_sentence).join(' ');

String _sentence(String said) =>
    RegExp(r'[.!?…]$').hasMatch(said) ? said : '$said.';

String? modelPurpose(ReaderStrings words, Model model) {
  final said = [
    for (final trait in traitsOf(model))
      switch (trait) {
        ModelTrait.picks => words.modelPicks,
        ModelTrait.quickEveryday => words.modelQuickEveryday,
        ModelTrait.thoroughEveryday => words.modelThoroughEveryday,
        ModelTrait.quick => words.modelQuick,
        ModelTrait.thorough => words.modelThorough,
        ModelTrait.everyday => words.modelEveryday,
        ModelTrait.older => words.modelOlder,
        ModelTrait.heavy => words.modelHeavy,
        ModelTrait.paid => words.modelPaid,
        ModelTrait.free => words.modelFree,
      },
  ];
  return said.isEmpty ? null : said.join('. ');
}

class _ModelRow extends StatelessWidget {
  const _ModelRow(
    this.model, {
    required this.chosen,
    required this.run,
    this.mark,
    this.thinking,
  });
  final Model model;
  final bool chosen;
  final VoidCallback run;
  final Widget? mark;
  final ValueNotifier<ThinkingLevel>? thinking;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final about = modelPurpose(context.words, model);
    final row = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 46),
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(18, 7, 18, 7),
        child: Row(
          children: [
            SizedBox(width: 20, child: Center(child: mark)),
            gap(12),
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
                    text(about, 15, color: muted, height: 1.28),
                ],
              ),
            ),
            if (chosen) ...[
              gap(10),
              WpGlyph(Icons.check, size: 19, color: tone.accent),
            ],
          ],
        ),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          button: true,
          selected: chosen,
          label: [model.label, model.owner.label, ?about].join(', '),
          onTap: run,

          child: HeardFocus(
            child: RowRing(
              (focused) => InkWell(
                onFocusChange: focused,
                onTap: run,
                splashColor: Colors.transparent,
                highlightColor: tone.ink.withValues(alpha: .08),
                child: row,
              ),
            ),
          ),
        ),
        if (thinking case final level? when chosen && model.reasoning)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(50, 3, 18, 10),
            child: ThinkingControl(level),
          ),
      ],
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
                            Haptics.selection();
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
