use crate::entity::id::EntityId;
use crate::entity::PendingSpawn;

#[derive(Default)]
pub(crate) struct CommandBuffer {
    commands: Vec<WorldCommand>,
}

pub(crate) enum WorldCommand {
    Spawn { id: EntityId, pending: PendingSpawn },
    Destroy(EntityId),
}

impl CommandBuffer {
    pub(crate) fn push(&mut self, command: WorldCommand) {
        self.commands.push(command);
    }

    pub(crate) fn drain(&mut self) -> Vec<WorldCommand> {
        std::mem::take(&mut self.commands)
    }
}
