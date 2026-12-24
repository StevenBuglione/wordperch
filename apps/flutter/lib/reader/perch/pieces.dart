import 'package:material_ui/material_ui.dart';

import '../../ui/press.dart';
import '../../ui/tones.dart';
import '../../ui/typography.dart';
import 'director.dart';
import 'palette.dart';

PerchPalette perchPalette(BuildContext context) =>
    PerchPalette.of(dark: Tones.of(context) != Tones.paper);

Color perchQuiet(BuildContext context) => Tones.of(context) == Tones.contrast
    ? Tones.contrast.secondary
    : perchPalette(context).quiet;

class PerchGroup extends StatefulWidget {
  const PerchGroup(this.rows, {this.indent = 0, super.key});
  final List<Widget> rows;
  final double indent;
  @override
  State<PerchGroup> createState() => _PerchGroupState();
}

class _PerchGroupState extends State<PerchGroup> {
  bool focused = false;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final strong = Tones.of(context) == Tones.contrast;
    final shape = BorderRadius.circular(18);
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (value) => setState(() => focused = value),
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          borderRadius: shape,
          border: focused || strong
              ? Border.all(
                  width: 1.5,
                  strokeAlign: BorderSide.strokeAlignOutside,
                  color: palette.ink.withValues(alpha: strong ? .8 : .45),
                )
              : null,
        ),
        child: DecoratedBox(
          decoration: BoxDecoration(color: palette.fill, borderRadius: shape),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (i, row) in widget.rows.indexed) ...[
                if (i > 0)
                  Padding(
                    padding: EdgeInsetsDirectional.only(start: widget.indent),
                    child: SizedBox(
                      height: .5,
                      child: ColoredBox(color: palette.line),
                    ),
                  ),
                row,
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class PerchField extends StatefulWidget {
  const PerchField({
    required this.director,
    required this.controller,
    required this.label,
    required this.enabled,
    this.gaze = PerchGaze.closer,
    this.secret = false,
    this.keyboard,
    this.hints,
    this.action = TextInputAction.next,
    this.submit,
    this.changed,
    this.focusNode,
    super.key,
  });
  final PerchDirector director;
  final TextEditingController controller;
  final String label;
  final bool enabled, secret;
  final PerchGaze gaze;
  final TextInputType? keyboard;
  final List<String>? hints;
  final TextInputAction action;
  final VoidCallback? submit, changed;
  final FocusNode? focusNode;
  @override
  State<PerchField> createState() => _PerchFieldState();
}

class _PerchFieldState extends State<PerchField> {
  late final own = widget.focusNode == null ? FocusNode() : null;
  int length = 0;
  FocusNode get node => widget.focusNode ?? own!;

  @override
  void initState() {
    super.initState();
    length = widget.controller.text.length;
    node.addListener(_look);
  }

  @override
  void dispose() {
    node.removeListener(_look);
    own?.dispose();
    super.dispose();
  }

  void _look() =>
      widget.director.look(node.hasFocus ? widget.gaze : PerchGaze.ahead);

  void _typed(String text) {
    if (text.length > length) {
      widget.director.typed(
        widget.secret ? null : text.substring(text.length - 1),
      );
    }
    length = text.length;
    widget.changed?.call();
  }

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    return Semantics(
      label: widget.label,
      child: TextField(
        controller: widget.controller,
        focusNode: node,
        enabled: widget.enabled,
        obscureText: widget.secret,
        autocorrect: false,
        enableSuggestions: false,
        enableIMEPersonalizedLearning: false,
        keyboardType: widget.keyboard,
        autofillHints: widget.hints,
        textInputAction: widget.action,
        scrollPadding: EdgeInsets.fromLTRB(
          20,
          20,
          20,
          widget.secret ? 88 : 140,
        ),
        onTap: widget.director.finish,
        onChanged: _typed,
        onSubmitted: widget.submit == null ? null : (_) => widget.submit!(),
        style: type(17, tracking: -.2, height: 1.3, color: palette.ink),
        decoration: _face(widget.label, perchQuiet(context)),
      ),
    );
  }
}

InputDecoration _face(String label, Color quiet) => InputDecoration(
  hint: ExcludeSemantics(
    child: Text(
      label,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: type(17, tracking: -.2, height: 1.3, color: quiet),
    ),
  ),
  isCollapsed: true,
  filled: false,
  border: InputBorder.none,
  enabledBorder: InputBorder.none,
  focusedBorder: InputBorder.none,
  disabledBorder: InputBorder.none,
  contentPadding: const EdgeInsets.symmetric(horizontal: 18, vertical: 16),
);

class PerchFieldFace extends StatelessWidget {
  const PerchFieldFace(this.label, this.value, {super.key});
  final String label, value;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 16),
    child: Text(
      value.isEmpty ? label : value,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: type(
        17,
        tracking: -.2,
        height: 1.3,
        color: value.isEmpty ? perchQuiet(context) : perchPalette(context).ink,
      ),
    ),
  );
}

class PerchButton extends StatelessWidget {
  const PerchButton(
    this.label,
    this.run, {
    this.main = true,
    this.icon,
    super.key,
  });
  final String label;
  final VoidCallback? run;
  final bool main;
  final Widget? icon;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final ink = main ? palette.buttonInk : palette.ink;
    final face = Opacity(
      opacity: run == null ? .55 : 1,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: main ? palette.button : palette.fill,
          borderRadius: BorderRadius.circular(26),
          border: !main && Tones.of(context) == Tones.contrast
              ? Border.all(color: palette.ink.withValues(alpha: .8))
              : null,
        ),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 52),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              spacing: 9,
              children: [
                ?icon,
                Flexible(
                  child: Text(
                    label,
                    textAlign: TextAlign.center,
                    style: type(
                      17,
                      weight: FontWeight.w600,
                      tracking: -.2,
                      height: 1.25,
                      color: ink,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    return run == null
        ? Semantics(
            button: true,
            enabled: false,
            liveRegion: true,
            label: label,
            excludeSemantics: true,
            child: face,
          )
        : Press(label, run!, face, radius: 26);
  }
}

class PerchLink extends StatelessWidget {
  const PerchLink(this.label, this.run, {this.strong = false, super.key});
  final String label;
  final VoidCallback? run;
  final bool strong;
  @override
  Widget build(BuildContext context) => TextButton(
    onPressed: run,
    style: TextButton.styleFrom(
      minimumSize: const Size(44, 44),
      padding: const EdgeInsets.symmetric(horizontal: 8),
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      visualDensity: VisualDensity.standard,
      splashFactory: NoSplash.splashFactory,
      foregroundColor: strong ? perchPalette(context).ink : perchQuiet(context),
      disabledForegroundColor: perchQuiet(context).withValues(alpha: .4),
      textStyle: type(15, weight: FontWeight.w500, height: 1.3),
    ),
    child: Text(label, textAlign: TextAlign.center),
  );
}

class PerchFoot extends StatelessWidget {
  const PerchFoot(this.links, {super.key});
  final List<Widget> links;
  @override
  Widget build(BuildContext context) => links.length == 1
      ? Center(child: links.single)
      : OverflowBar(
          alignment: MainAxisAlignment.spaceBetween,
          overflowAlignment: OverflowBarAlignment.center,
          children: links,
        );
}

class PerchMessage extends StatelessWidget {
  const PerchMessage(this.words, {this.wrong = false, super.key});
  final String words;
  final bool wrong;
  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: wrong,
    child: Text(
      words,
      textAlign: TextAlign.center,
      style: type(
        15,
        height: 1.4,
        color: wrong ? perchPalette(context).wrong : perchQuiet(context),
      ),
    ),
  );
}
