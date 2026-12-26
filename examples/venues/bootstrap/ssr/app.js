import { Head, Link, createInertiaApp, router } from "@inertiajs/react";
import { useState } from "react";
import { Rsc, preloadServerContent, registerClientComponents } from "inertia-rsc";
import { Fragment, jsx, jsxs } from "react/jsx-runtime";
import createServer from "@inertiajs/react/server";
import { renderToString } from "react-dom/server";
// \0rolldown/runtime.js
var __defProp = Object.defineProperty;
var __exportAll = (all, flags) => {
	let target = Object.setPrototypeOf({}, null);
	for (var name in all) __defProp(target, name, {
		get: all[name],
		enumerable: true
	});
	if (!(flags & 1)) __defProp(target, Symbol.toStringTag, { value: "Module" });
	return flags & 2 ? target : Object.preventExtensions(target);
};
// resources/js/pages/Venues.tsx
var Venues_exports = /* @__PURE__ */ __exportAll({ default: () => Venues });
/**
* An ordinary Inertia page. The bar is React state of this page; everything
* below it was rendered by Rust from `resources/rsx/pages.rsx`.
*/
function Venues({ query, content }) {
	const [clicks, setClicks] = useState(0);
	return /* @__PURE__ */ jsxs(Fragment, { children: [
		/* @__PURE__ */ jsx(Head, { title: query ? `“${query}” · Wedding venues` : "Wedding venues" }),
		/* @__PURE__ */ jsxs("nav", {
			className: "topbar",
			children: [
				/* @__PURE__ */ jsx("strong", { children: "Inertia page (.tsx)" }),
				/* @__PURE__ */ jsx(Link, {
					href: "/",
					children: "All venues"
				}),
				/* @__PURE__ */ jsxs("button", {
					className: "layout-counter",
					onClick: () => setClicks(clicks + 1),
					children: ["Layout clicks: ", clicks]
				})
			]
		}),
		/* @__PURE__ */ jsx(Rsc, { content })
	] });
}
// resources/js/components/FavoriteButton.tsx
/** The favorite toggle of a venue card. The card itself is rendered in Rust. */
function FavoriteButton({ name }) {
	const [favorite, setFavorite] = useState(false);
	return /* @__PURE__ */ jsx("button", {
		className: "favorite",
		"aria-pressed": favorite,
		"aria-label": favorite ? `Remove ${name} from favorites` : `Add ${name} to favorites`,
		onClick: () => setFavorite(!favorite),
		children: favorite ? "♥" : "♡"
	});
}
// resources/js/components/SearchBox.tsx
/**
* Searches as you type through Inertia's router, so the request is
* an ordinary Inertia visit that Rust answers. `preserveState` keeps this
* component (and its focus) mounted while the server-rendered list changes.
*/
function SearchBox({ query }) {
	const [value, setValue] = useState(query);
	return /* @__PURE__ */ jsx("form", {
		method: "get",
		onSubmit: (event) => event.preventDefault(),
		children: /* @__PURE__ */ jsx("input", {
			className: "search",
			type: "search",
			name: "q",
			placeholder: "Search by name or city",
			"aria-label": "Search venues",
			value,
			onChange: (event) => {
				const next = event.target.value;
				setValue(next);
				router.get(window.location.pathname, next ? { q: next } : {}, {
					replace: true,
					preserveState: true,
					preserveScroll: true
				});
			}
		})
	});
}
// resources/js/ssr.tsx
registerClientComponents({
	SearchBox,
	FavoriteButton
});
var renderPage = async (page) => {
	await preloadServerContent(page.props);
	return createInertiaApp({
		page,
		render: renderToString,
		resolve: (name) => (/* #__PURE__ */ Object.assign({ "./pages/Venues.tsx": Venues_exports }))[`./pages/${name}.tsx`],
		setup: ({ App, props }) => /* @__PURE__ */ jsx(App, { ...props })
	});
};
createServer(renderPage);
export { renderPage as default };

//# sourceMappingURL=app.js.map