import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/test_me/book_look.dart';
import '../../ui/test_me/book_painter.dart';
import '../../ui/test_me/book_pose.dart';
import '../../ui/test_me/book_poses.dart';
import 'line_flight.dart';
import 'props.dart';
import 'questions.dart';

class BookStage extends ChangeNotifier {
  BookStage(this.look, this.round, TickerProvider ticker)
    : _camera = AnimationController.unbounded(vsync: ticker, value: 1) {
    _camera.addListener(notifyListeners);
  }

  final BookLook look;
  final TestRound round;
  final AnimationController _camera;
  BookPose? _from, _to;
  Size size = Size.zero;
  bool still = false;
  List<Parting> partings = const [];

  BookPoses get poses => BookPoses(look, size);
  BookPose get pose => _from == null
      ? _to ?? poses.front()
      : BookPose.lerp(_from!, _to!, _camera.value);
  BookPose get goal => _to ?? pose;

  void place(BookPose to) {
    _from = null;
    _to = to;
    _camera.value = 1;
    notifyListeners();
  }

  void go(BookPose to, {SpringDescription? feel}) {
    _from = pose;
    _to = to;
    _camera.value = 0;
    _camera.spring(1, feel ?? camera, still: still, speed: 0);
  }

  void part(List<Parting> next) {
    partings = next;
    notifyListeners();
  }

  static final camera = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 900),
    bounce: .06,
  );
  static final page = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 760),
    bounce: .1,
  );

  @override
  void dispose() {
    _camera.dispose();
    super.dispose();
  }
}

class BookLayer extends StatelessWidget {
  const BookLayer(this.stage, this.part, {super.key});
  final BookStage stage;
  final BookPart part;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ExcludeSemantics(
      child: RepaintBoundary(
        child: CustomPaint(
          size: Size.infinite,
          painter: BookPainter(
            stage.look,
            pose: () => stage.pose,
            part: part,
            partings: () => stage.partings,
            repaint: stage,
          ),
        ),
      ),
    ),
  );
}

class Asked extends StatelessWidget {
  const Asked(
    this.question, {
    this.large = 30,
    this.label = 1,
    this.line = true,
    super.key,
  });
  final TestQuestion question;
  final double large, label;
  final bool line;

  static double titleFoot(BuildContext context, TestQuestion q, double large) {
    final size = MediaQuery.sizeOf(context);
    final title = TextPainter(
      text: TextSpan(
        text: q.ask,
        style: type(
          large,
          weight: FontWeight.w700,
          tracking: -.8,
          height: 1.14,
          optical: true,
        ),
      ),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.textScalerOf(context),
    )..layout(maxWidth: size.width - 56);
    final foot = 124 + title.height;
    title.dispose();
    return foot;
  }

  static double lineSize(String line) => line.length > 60 ? 29 : 36;

  static LineFlight? flight(
    BuildContext context,
    TestQuestion q,
    PagePlan plan,
    double top,
  ) {
    final scaler = MediaQuery.textScalerOf(context);
    if (!plan.whole || MediaQuery.disableAnimationsOf(context)) return null;
    final ask = TextPainter(
      text: TextSpan(
        text: q.ask,
        style: type(20, weight: FontWeight.w600, tracking: -.45, height: 1.14),
      ),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: plan.width - 16);
    final high = ask.height;
    ask.dispose();
    return LineFlight(
      line: q.line,
      passage: q.passage,
      lit: q.lit.first,
      width: plan.width - PagePlan.inset * 2,
      largeWidth: plan.width - 16,
      largeAt: Offset(28, top + high + 12),
      smallAt: Offset(plan.left + PagePlan.inset, plan.top + PagePlan.head),
      scaler: scaler,
      ink: Tones.of(context).ink,
      landsIn: paperInk,
      largest: lineSize(q.line),
      leading: 1.16,
      smallSize: 21,
    );
  }

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          header: true,
          child: Text(
            question.ask,
            style: type(
              question.line.isEmpty ? large : 20,
              weight: question.line.isEmpty ? FontWeight.w700 : FontWeight.w600,
              color: question.line.isEmpty
                  ? ink
                  : ink.withValues(alpha: .78 * label),
              tracking: question.line.isEmpty ? -.8 : -.45,
              height: 1.14,
              optical: true,
            ),
          ),
        ),
        if (question.line.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: Text(
              question.line,
              style: type(
                lineSize(question.line),
                book: true,
                color: ink.withValues(alpha: line ? 1 : 0),
                height: 1.16,
                tracking: -.5,
                optical: true,
              ),
            ),
          ),
      ],
    );
  }
}

typedef SceneDone = void Function({required bool right});
