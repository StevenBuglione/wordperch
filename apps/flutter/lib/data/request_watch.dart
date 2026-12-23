import '../domain/device_report.dart' show Trace;
import 'api/operations.g.dart';

abstract interface class RequestWatch {
  Trace trace();
  void asked(Operation op, Map<String, String> query, Trace trace);
  void answered(
    Operation op,
    Trace trace,
    Duration took, {
    int? status,
    bool waits = false,
  });
}
