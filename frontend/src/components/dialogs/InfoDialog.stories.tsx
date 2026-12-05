import { fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { InfoDialog } from './InfoDialog';

const meta = preview.meta({
    title: 'Components/Dialogs/InfoDialog',
    component: InfoDialog,
    parameters: {
        layout: 'fullscreen',
    },
});

export const Default = meta.story({
    args: {
        setShowInfo: fn(),
    },
    parameters: {
        docs: {
            description: {
                story: 'Default info dialog with GitHub link, author contact, and donation options.',
            },
        },
    },
});
