abstract interface class ReportStore {
  Future<String?> read(String owner);
  Future<void> write(String owner, String? saved);
}

class MemoryReports implements ReportStore {
  final kept = <String, String>{};
  @override
  Future<String?> read(String owner) async => kept[owner];

  @override
  Future<void> write(String owner, String? saved) async {
    if (saved == null) {
      kept.remove(owner);
    } else {
      kept[owner] = saved;
    }
  }
}
