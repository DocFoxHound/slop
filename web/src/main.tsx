// SPDX-License-Identifier: AGPL-3.0-or-later
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter, Navigate, RouterProvider } from "react-router";

import { takeCampaign } from "./campaign";
import { Layout } from "./components/Layout";
import { Admin } from "./pages/Admin";
import { AppPage } from "./pages/AppPage";
import { RegisterBranch } from "./pages/Branch";
import { Guide } from "./pages/Guide";
import { Account } from "./pages/Account";
import { CombineAccounts, DesktopApprove, SignIn, SignUp } from "./pages/Auth";
import { ConnectAi, ConnectAiDevice } from "./pages/ConnectAi";
import { GameSignin } from "./pages/GameSignin";
import { LegalIndex, LegalPage } from "./pages/Legal";
import { Library } from "./pages/Library";
import { Notifications } from "./pages/Notifications";
import { Profile } from "./pages/Profile";
import { Releases } from "./pages/Releases";
import { Builds } from "./pages/Builds";
import { Fixes } from "./pages/Fixes";
import { Manage } from "./pages/Manage";
import { Players } from "./pages/Players";
import { AppSettings } from "./pages/AppSettings";
import { MakerStats } from "./pages/MakerStats";
import { Download } from "./pages/Download";
import { ChatPage } from "./pages/Chat";
import { FriendsPage } from "./pages/Friends";
import { Browse, CategoryAll, CategoryPage, Community, MadeWithPeople, NotFound, Search, TagPage, Upcoming } from "./pages/Listing";
import { AppEditor, Publish } from "./pages/Publish";
import { HowRatings } from "./pages/HowRatings";
import { JobPage, MyJobs } from "./pages/Jobs";
import { People, PersonPage } from "./pages/People";
import { PeopleEdit } from "./pages/PeopleEdit";
import { Sim } from "./pages/Sim";
import { Transparency } from "./pages/Transparency";
import { Awards } from "./pages/Awards";
import { BuildOff } from "./pages/BuildOff";
import { JamPage, Jams } from "./pages/Jams";
import { Source } from "./pages/Source";
import { Contact } from "./pages/Contact";
import { Verify } from "./pages/Verify";
import { BountiesPage, BountyPage } from "./pages/Bounties";
import { Discover } from "./pages/Discover";
import { Store } from "./pages/Store";
import { ShelfPage } from "./pages/ShelfPage";
import { Team, Teams } from "./pages/Teams";
import { SessionProvider } from "./session";
import "./styles.css";

// Before the router reads the address.
takeCampaign();

const router = createBrowserRouter([
  {
    element: <Layout />,
    children: [
      { path: "/", element: <Store /> },
      { path: "/search", element: <Search /> },
      { path: "/discover", element: <Discover /> },
      // The tab's old name and address: old links keep working.
      { path: "/recommended", element: <Navigate to="/discover" replace /> },
      { path: "/ratings", element: <HowRatings /> },
      { path: "/upcoming", element: <Upcoming /> },
      { path: "/community", element: <Community /> },
      { path: "/browse", element: <Browse /> },
      { path: "/browse/:slug", element: <CategoryPage /> },
      { path: "/browse/:slug/all", element: <CategoryAll /> },
      { path: "/tag/:slug", element: <TagPage /> },
      { path: "/app/:slug", element: <AppPage /> },
      { path: "/app/:slug/branch", element: <RegisterBranch /> },
      { path: "/publish", element: <Publish /> },
      { path: "/publish/guide", element: <Guide /> },
      { path: "/publish/new", element: <AppEditor /> },
      // Before /publish/:slug: "stats" is the tab, never an app (catalog.rs RESERVED_SLUGS).
      { path: "/publish/stats", element: <MakerStats /> },
      { path: "/publish/:slug", element: <AppEditor /> },
      { path: "/publish/:slug/releases", element: <Releases /> },
      { path: "/publish/:slug/builds", element: <Builds /> },
      { path: "/publish/:slug/fixes", element: <Fixes /> },
      { path: "/publish/:slug/manage", element: <Manage /> },
      { path: "/publish/:slug/players", element: <Players /> },
      { path: "/publish/:slug/settings", element: <AppSettings /> },
      { path: "/library/:slug?", element: <Library /> },
      { path: "/download", element: <Download /> },
      { path: "/admin", element: <Admin /> },
      { path: "/desktop-signin/:id", element: <DesktopApprove /> },
      { path: "/connect-ai", element: <ConnectAi /> },
      { path: "/connect-ai/device", element: <ConnectAiDevice /> },
      { path: "/connect-ai/:id", element: <ConnectAi /> },
      { path: "/game-signin", element: <GameSignin /> },
      { path: "/game-signin/:id", element: <GameSignin /> },
      { path: "/signin", element: <SignIn /> },
      { path: "/signup", element: <SignUp /> },
      { path: "/account", element: <Account /> },
      { path: "/account/combine", element: <CombineAccounts /> },
      { path: "/account/:section", element: <Account /> },
      { path: "/legal", element: <LegalIndex /> },
      { path: "/notifications", element: <Notifications /> },
      { path: "/notifications/:kind", element: <Notifications /> },
      { path: "/u/:id", element: <Profile /> },
      { path: "/chat", element: <ChatPage /> },
      { path: "/chat/:id", element: <ChatPage /> },
      { path: "/friends", element: <FriendsPage /> },
      { path: "/teams", element: <Teams /> },
      { path: "/teams/:slug", element: <Team /> },
      { path: "/shelf/:slug", element: <ShelfPage /> },
      { path: "/legal/:kind", element: <LegalPage /> },
      { path: "/transparency", element: <Transparency /> },
      { path: "/awards", element: <Awards /> },
      { path: "/build-off", element: <BuildOff /> },
      { path: "/jams", element: <Jams /> },
      { path: "/jams/:slug", element: <JamPage /> },
      { path: "/source", element: <Source /> },
      { path: "/contact", element: <Contact /> },
      { path: "/verify", element: <Verify /> },
      { path: "/bounties", element: <BountiesPage /> },
      { path: "/bounties/:id", element: <BountyPage /> },
      { path: "/people", element: <People /> },
      { path: "/people/me", element: <PeopleEdit /> },
      { path: "/people/jobs", element: <MyJobs /> },
      { path: "/people/:handle", element: <PersonPage /> },
      { path: "/jobs/:id", element: <JobPage /> },
      { path: "/made-with-people", element: <MadeWithPeople /> },
      { path: "/sim", element: <Sim /> },
      { path: "*", element: <NotFound /> },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <SessionProvider>
      <RouterProvider router={router} />
    </SessionProvider>
  </StrictMode>,
);
