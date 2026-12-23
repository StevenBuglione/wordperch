import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/typography.dart';
import 'keyboard.dart';

typedef PreviewStep = ({String title, VoidCallback run});

class PreviewLook extends ChangeNotifier {
  PreviewLook({
    this.width = 402,
    this.height = 874,
    this.scale = 1,
    this.still = false,
  });
  double width, height, scale;
  bool still;

  void change({double? width, double? height, double? scale, bool? still}) {
    this.width = width ?? this.width;
    this.height = height ?? this.height;
    this.scale = scale ?? this.scale;
    this.still = still ?? this.still;
    notifyListeners();
  }
}

class PreviewFrame extends StatelessWidget {
  const PreviewFrame({
    required this.look,
    required this.style,
    required this.paper,
    required this.steps,
    required this.child,
    this.bare = false,
    super.key,
  });
  final PreviewLook look;
  final Listenable style;
  final ValueGetter<bool> paper;
  final List<PreviewStep> steps;
  final bool bare;
  final Widget child;

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: TextDirection.ltr,
    child: ListenableBuilder(
      listenable: Listenable.merge([look, style]),
      child: child,
      builder: (context, app) {
        final view = MediaQuery.of(context);
        if (view.size.width < 600) {
          return MediaQuery(
            data: view.copyWith(
              disableAnimations: look.still || view.disableAnimations,
              textScaler: look.scale == 1
                  ? null
                  : TextScaler.linear(look.scale),
            ),
            child: DisplayScope(
              false,
              phoneScreen: true,
              child: bare ? _Phone(look, paper, app!) : app!,
            ),
          );
        }
        final fit = math.min(1.0, (view.size.height - 32) / look.height);
        return ColoredBox(
          color: const Color(0xff050506),
          child: Stack(
            children: [
              Center(
                child: SizedBox(
                  width: look.width * fit,
                  height: look.height * fit,
                  child: FittedBox(
                    child: Container(
                      width: look.width,
                      height: look.height,
                      foregroundDecoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(54),
                        border: Border.all(color: const Color(0xff34343a)),
                      ),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(54),
                        child: MediaQuery(
                          data: view.copyWith(
                            size: Size(look.width, look.height),
                          ),
                          child: _Phone(look, paper, app!),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              if (view.size.width > 760)
                Positioned(
                  top: 28,
                  bottom: 28,
                  right: 22,
                  width: 168,
                  child: SingleChildScrollView(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        for (final step in steps)
                          TextButton(
                            onPressed: step.run,
                            style: TextButton.styleFrom(
                              foregroundColor: const Color(0xff9b9ba4),
                              minimumSize: const Size(0, 30),
                              padding: const EdgeInsets.symmetric(
                                horizontal: 10,
                              ),
                              textStyle: type(13.5),
                            ),
                            child: Text(step.title),
                          ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    ),
  );
}

class _Phone extends StatefulWidget {
  const _Phone(this.look, this.paper, this.app);
  final PreviewLook look;
  final ValueGetter<bool> paper;
  final Widget app;

  @override
  State<_Phone> createState() => _PhoneState();
}

class _PhoneState extends State<_Phone> with SingleTickerProviderStateMixin {
  late final rise = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 300),
  );

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(check);
  }

  @override
  void dispose() {
    FocusManager.instance.removeListener(check);
    rise.dispose();
    super.dispose();
  }

  void check() {
    final focused = FocusManager.instance.primaryFocus?.context;
    final typing =
        focused?.findAncestorStateOfType<EditableTextState>() != null;
    if (typing) {
      unawaited(rise.forward());
    } else {
      unawaited(rise.reverse());
    }
  }

  @override
  Widget build(BuildContext context) {
    final view = MediaQuery.of(context);
    return AnimatedBuilder(
      animation: rise,
      builder: (context, app) {
        final up =
            PreviewKeyboard.height *
            const Cubic(.32, .72, 0, 1).transform(rise.value);
        final padding = EdgeInsets.only(top: 59, bottom: math.max(0, 34 - up));
        return MediaQuery(
          data: view.copyWith(
            padding: padding,
            viewPadding: const EdgeInsets.only(top: 59, bottom: 34),
            viewInsets: EdgeInsets.only(bottom: up),
            disableAnimations: widget.look.still || view.disableAnimations,
            textScaler: TextScaler.linear(widget.look.scale),
          ),
          child: Stack(
            fit: StackFit.expand,
            children: [
              DisplayScope(false, phoneScreen: true, child: app!),
              const _Status(),
              if (rise.value > 0)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: up - PreviewKeyboard.height,
                  height: PreviewKeyboard.height,
                  child: PreviewKeyboard(paper: widget.paper()),
                ),
              Positioned(
                bottom: 8,
                left: 0,
                right: 0,
                child: IgnorePointer(
                  child: Center(
                    child: Container(
                      width: 139,
                      height: 5,
                      decoration: BoxDecoration(
                        color: widget.paper()
                            ? const Color(0xd9000000)
                            : const Color(0xe6ffffff),
                        borderRadius: BorderRadius.circular(3),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        );
      },
      child: widget.app,
    );
  }
}

class _Status extends StatelessWidget {
  const _Status();

  @override
  Widget build(BuildContext context) => Positioned(
    top: 14,
    left: 0,
    right: 0,
    child: IgnorePointer(
      child: ExcludeSemantics(
        child: Center(
          child: Container(
            width: 122,
            height: 35,
            decoration: BoxDecoration(
              color: Colors.black,
              borderRadius: BorderRadius.circular(20),
            ),
          ),
        ),
      ),
    ),
  );
}
