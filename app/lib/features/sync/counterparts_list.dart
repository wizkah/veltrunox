import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The servers that have synced with this one, each with a way to forget it.
class CounterpartsList extends StatelessWidget {
  const CounterpartsList({
    required this.counterparts,
    required this.onForget,
    super.key,
  });

  final List<SyncCounterpart> counterparts;
  final void Function(SyncCounterpart counterpart) onForget;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        header: true,
        child: Text(
          SyncTexts.counterpartsTitle,
          style: Theme.of(context).textTheme.titleSmall,
        ),
      ),
      if (counterparts.isEmpty) Text(SyncTexts.noCounterparts),
      for (final counterpart in counterparts)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: AppSpace.s1),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(counterpart.name),
                    Text(
                      counterpart.completed
                          ? SyncTexts.lastSync(counterpart.syncedUntilMs)
                          : SyncTexts.notCompleted,
                      style: const TextStyle(color: AppColors.textSecondary),
                    ),
                  ],
                ),
              ),
              TextButton(
                onPressed: () => onForget(counterpart),
                child: Text(SyncTexts.forget),
              ),
            ],
          ),
        ),
    ],
  );
}
