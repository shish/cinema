import addonA11y from '@storybook/addon-a11y';
import addonDocs from '@storybook/addon-docs';
import { definePreview } from 'storybook-react-rsbuild';
import { themes } from 'storybook/theming';
import '../src/static/style.scss';

export default definePreview({
    addons: [addonDocs(), addonA11y()],
    parameters: {
        controls: {
            matchers: {
                color: /(background|color)$/i,
                date: /Date$/i,
            },
        },
        docs: {
            theme: themes.dark,
        },
    },
});
